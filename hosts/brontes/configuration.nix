# GPU rig: 6x RTX 3080 10GB, Celeron G3930 (no AVX), 8GB RAM, Gigabyte B250-FinTech.
{...}: {
  imports = [
    ../../modules/common.nix
    ../../modules/caches.nix
    ../../modules/nvidia.nix
    ./cerberus.nix
    ./dashboard.nix
    ./diagnostics.nix
    ./disk.nix
    ./llama.nix
    ./memory.nix
    ./metrics.nix
    ./tools.nix
  ];

  nixpkgs.hostPlatform = "x86_64-linux";

  boot.loader.systemd-boot.enable = true;
  boot.loader.systemd-boot.configurationLimit = 5;
  boot.loader.efi.canTouchEfiVariables = true;
  boot.initrd.availableKernelModules = ["xhci_pci" "ahci" "sd_mod" "usbhid" "usb_storage"];
  boot.kernelParams = ["pci=noaer"]; # x1 risers can flood the log with PCIe errors

  hardware.enableRedistributableFirmware = true;
  hardware.cpu.intel.updateMicrocode = true;
  zramSwap.enable = true;

  time.timeZone = "Europe/London";

  networking.hostName = "brontes";
  networking.useDHCP = true;
  systemd.network.links."10-lan" = {
    matchConfig.PermanentMACAddress = "e0:d5:5e:4f:35:3b";
    linkConfig = {
      Name = "lan0";
      WakeOnLan = "magic";
    };
  };

  system.stateVersion = "27.05";
}
