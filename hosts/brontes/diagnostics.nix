# Temporary, while the rig's hardware fault is being tracked down.
# When it's fixed, delete this file and its line in configuration.nix.
{
  lib,
  pkgs,
  ...
}: {
  # Don't load the model at boot. Start it with: systemctl start llama-cpp
  systemd.services.llama-cpp.wantedBy = lib.mkForce [];

  # Tools for checking the hardware
  environment.systemPackages = with pkgs; [
    dmidecode # motherboard and RAM
    lm_sensors # temperatures and voltages
    memtester # RAM test
    nvtopPackages.nvidia # live GPU graphs
    pciutils # lspci
    smartmontools # SSD health
    stress-ng # CPU and RAM load
  ];
}
