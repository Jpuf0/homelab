# Chat pages for the models on brontes, in a container that's always on, so your chats
# are still there when the rig is off.
#
# Both are on Tailscale only, over HTTPS (see serve.nix):
#   LibreChat    https://calliope.<your tailnet>.ts.net
#   SillyTavern  https://calliope.<your tailnet>.ts.net:8443
{...}: {
  imports = [
    ../../modules/common.nix
    ../../modules/proxmox-lxc.nix
    ./librechat.nix
    ./serve.nix
    ./sillytavern.nix
  ];

  networking.hostName = "calliope";
  time.timeZone = "Europe/London";

  system.stateVersion = "27.05";
}
