# A sandbox for the models on brontes to search the web and run commands in.
#
# Assume a web page could talk a model into doing something nasty here. So it can reach
# the internet but not the rest of the network (see firewall.nix), it isn't on Tailscale,
# and there's nothing on it worth taking. If it ever gets messed up, delete /home/agent.
{
  lib,
  pkgs,
  ...
}: {
  imports = [
    ../../modules/common.nix
    ../../modules/proxmox-lxc.nix
    ./firewall.nix
    ./search.nix
  ];

  networking.hostName = "steropes";
  time.timeZone = "Europe/London";
  services.tailscale.enable = lib.mkForce false;

  # Who the models are when they run things. brontes logs in with this key.
  users.users.agent = {
    isNormalUser = true;
    openssh.authorizedKeys.keys = [
      "restrict ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAILpO8fepT4XlA9eurKOL3pmBlHQ5RFHtmqJAwyFOUGBp llama@brontes"
    ];
  };
  security.sudo.enable = false;
  nix.settings.allowed-users = ["root"];

  # Stop a runaway program from taking the container down with it
  systemd.slices."user-".sliceConfig = {
    MemoryMax = "75%";
    TasksMax = 500;
  };

  # Things for the models to use
  environment.systemPackages = with pkgs; [
    curl
    fd
    file
    gcc
    git
    jq
    nodejs
    ripgrep
    unzip
    (python3.withPackages (python: with python; [beautifulsoup4 matplotlib numpy pandas requests sympy]))
  ];

  system.stateVersion = "27.05";
}
