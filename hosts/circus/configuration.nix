{...}: {
  imports = [
    ../../modules/common.nix
    ../../modules/caches.nix
    ../../modules/proxmox-vm.nix
    ./circus.nix
  ];

  proxmox.qemuConf = {
    name = "circus";
    cores = 4;
    memory = 8 * 1024;
  };

  networking.hostName = "circus";

  system.stateVersion = "26.05";
}
