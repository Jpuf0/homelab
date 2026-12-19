{modulesPath, ...}: {
  imports = [(modulesPath + "/virtualisation/proxmox-image.nix")];

  proxmox = {
    qemuConf = {
      name = "circus";
      cores = 4;
      memory = 8 * 1024;
    };
    cloudInit.enable = false; # defaults to on and expects a local-lvm storage
  };

  networking.hostName = "circus";
  services.openssh.enable = true;
  users.users.root.openssh.authorizedKeys.keys = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIZo10cNB5/5VE6P3fgbZ6qgpLMqqAXF4vmZdOVemMWa jpuf@jpuf.xyz"];
  services.tailscale.enable = true;
  nix.settings.experimental-features = ["nix-command" "flakes"];

  system.stateVersion = "26.05";
}
