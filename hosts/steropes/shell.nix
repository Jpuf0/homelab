# What the models can run. There are only a few basics here, and they use nix to borrow
# anything else, so nothing piles up. cerberus tells them how (see hosts/brontes).
{
  pkgs,
  nix-index-database,
  ...
}: let
  index = nix-index-database.packages.${pkgs.stdenv.hostPlatform.system}.nix-index-with-small-db;

  # Says how to get a command that isn't here, so a model can try again.
  missing-command = pkgs.writeShellApplication {
    name = "missing-command";
    runtimeInputs = [index pkgs.gawk pkgs.coreutils];
    text = ''
      echo "$1: not installed here. Don't install it, borrow it with nix." >&2
      case "$1" in
        # The index has odd ideas about these
        python | python3 | pip | pip3) packages=python3 ;;
        node | npm | npx) packages=nodejs ;;
        cc | gcc | g++ | c++) packages=gcc ;;
        make) packages=gnumake ;;
        *)
          # One with the same name first, then the shortest names
          packages=$(nix-locate --minimal --whole-name --at-root --type x --type s "/bin/$1" |
            awk -v name="$1" '!/^\(/ { sub(/\.[a-z]+$/, ""); print ($0 != name), length, $0 }' |
            sort -n | awk '!seen[$3]++ { print $3 }' | head -n 3)
          ;;
      esac
      if [ -z "$packages" ]; then
        echo "No package has it. Try: nix search nixpkgs <word>" >&2
      fi
      for package in $packages; do
        echo "  nix shell nixpkgs#$package -c $1 ..." >&2
      done
      if [ "$packages" = python3 ]; then
        echo "Need libraries? python-with numpy,pandas script.py" >&2
      fi
      exit 127
    '';
  };

  # Python with libraries, as nix's own way of doing it is awkward to get right:
  # python-with numpy,pandas script.py
  python-with = pkgs.writeShellApplication {
    name = "python-with";
    text = ''
      if [ $# -lt 2 ] || [[ ! "$1" =~ ^[A-Za-z0-9_.,-]+$ ]]; then
        echo "Use it like: python-with numpy,pandas script.py" >&2
        exit 2
      fi
      libraries=''${1//,/ }
      shift
      exec nix shell --impure --expr \
        "(import <nixpkgs> {}).python3.withPackages (p: with p; [ $libraries ])" -c python3 "$@"
    '';
  };

  # Normal bash, except for what it does when a command is missing
  shell = pkgs.writeShellApplication {
    name = "agent-shell";
    text = ''
      command_not_found_handle() { ${missing-command}/bin/missing-command "$@"; }
      export -f command_not_found_handle
      exec ${pkgs.bashInteractive}/bin/bash "$@"
    '';
    derivationArgs.passthru.shellPath = "/bin/agent-shell";
  };
in {
  users.users.agent = {
    inherit shell;
    ignoreShellProgramCheck = true;
  };
  nix.settings.allowed-users = ["root" "agent"];
  nix.nixPath = ["nixpkgs=flake:nixpkgs"]; # for nix-shell

  environment.systemPackages = with pkgs; [
    python-with
    curl
    fd
    file
    git
    jq
    ripgrep
    unzip
  ];
}
