# Numbers for Prometheus, reachable over Tailscale only:
#   :9100  the machine, plus llama-server, voltages and GPU links (see metrics.sh)
#   :9835  the GPUs
{
  config,
  pkgs,
  ...
}: let
  folder = "/var/lib/rig-metrics";
in {
  services.prometheus.exporters = {
    node = {
      enable = true;
      enabledCollectors = ["systemd"];
      extraFlags = ["--collector.textfile.directory=${folder}"];
    };
    nvidia-gpu.enable = true;
  };

  # Things no exporter covers. The node exporter picks up the file this writes.
  systemd.services.rig-metrics = {
    description = "Collect llama-server, voltage and GPU link metrics";
    after = ["llama-api-key.service"];
    path = with pkgs; [config.hardware.nvidia.package.bin curl gawk jq lm_sensors];
    script = builtins.readFile ./metrics.sh;
    serviceConfig = {
      Type = "oneshot";
      StateDirectory = "rig-metrics";
      WorkingDirectory = folder;
    };
  };
  systemd.timers.rig-metrics = {
    wantedBy = ["timers.target"];
    timerConfig = {
      OnBootSec = "20s";
      OnUnitActiveSec = "15s";
      AccuracySec = "1s";
    };
  };

  networking.firewall.interfaces.tailscale0.allowedTCPPorts = [
    config.services.prometheus.exporters.node.port
    config.services.prometheus.exporters.nvidia-gpu.port
  ];
}
