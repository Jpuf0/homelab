# Checks the models' tool calls before they run (see pkgs/cerberus). It answers on the
# address you use for llama-server, and passes everything else straight through.
{
  config,
  lib,
  pkgs,
  ...
}: let
  port = 8080;
  # On Tailscale only, as llama-server has the same port on 127.0.0.1
  address = "100.117.126.94:${toString port}";
  cerberus = pkgs.callPackage ../../pkgs/cerberus {};
in {
  systemd.services.cerberus = {
    description = "Guard for the models' tool calls";
    wantedBy = ["multi-user.target"];
    after = ["network.target"];
    environment = {
      # The models see this in the shell tool's description
      CERBERUS_SHELL_NOTE = ''
        This is a NixOS sandbox with only the basics (git, curl, jq, ripgrep, unzip). Never install anything permanently, so no `nix profile install` or `nix-env -i`. Borrow what you need for a single command instead:
        - nix shell nixpkgs#ffmpeg -c ffmpeg -i in.mp4 out.gif
        - nix shell nixpkgs#gcc nixpkgs#gnumake -c make
        - nix run nixpkgs#cowsay -- hello
        - Python with libraries: python-with numpy,pandas script.py (or python-with numpy -c 'print(1)')
        The first use of a package has to download it, so set timeout to 60, or run it in the background if it's a big one.
        After -c, write the command without quotes round the whole thing. To use pipes or &&, do: nix shell nixpkgs#jq -c sh -c 'cat a.json | jq .'
        Not sure of a package's name? Try the command by itself, and it'll tell you which package has it.
        Give each project its own folder in /home/agent. Folders nobody has touched for 14 days get deleted, except for anything in /home/agent/keep.'';
      CERBERUS_LISTEN = address;
      CERBERUS_UPSTREAM = "http://127.0.0.1:${toString config.services.llama-cpp.settings.port}";
    };
    serviceConfig = {
      ExecStart = lib.getExe' cerberus "cerberus";
      Restart = "always";
      RestartSec = 5;
      DynamicUser = true;
      CapabilityBoundingSet = "";
      MemoryMax = "1G";
      NoNewPrivileges = true;
      ProtectHome = true;
      ProtectSystem = "strict";
      RestrictAddressFamilies = ["AF_INET"];
    };
  };
  # Lets it start before Tailscale has set up its address
  boot.kernel.sysctl."net.ipv4.ip_nonlocal_bind" = 1;
  networking.firewall.interfaces.tailscale0.allowedTCPPorts = [port];

  environment.systemPackages = [
    (pkgs.writeShellScriptBin "cerberus" ''
      export CERBERUS_API_KEY_FILE=/var/lib/secrets/llama-api-key
      exec ${lib.getExe' cerberus "cerberus"} "$@"
    '')
  ];
}
