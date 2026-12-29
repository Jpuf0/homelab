# Headless NVIDIA setup for compute.
{config, ...}: {
  nixpkgs.config.allowUnfree = true;

  hardware.graphics.enable = true;
  services.xserver.videoDrivers = ["nvidia"]; # loads the driver, no desktop needed
  hardware.nvidia = {
    open = true;
    nvidiaPersistenced = true;
  };

  # Cap every card at 220W (the 3080s default to 340W each).
  systemd.services.gpu-power-limit = {
    description = "Limit GPU power draw";
    wantedBy = ["multi-user.target"];
    after = ["nvidia-persistenced.service"];
    wants = ["nvidia-persistenced.service"];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      ExecStart = "${config.hardware.nvidia.package.bin}/bin/nvidia-smi -pl 220";
    };
  };
}
