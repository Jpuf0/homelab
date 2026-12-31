# Reads web pages for LibreChat's web search (see reader.py).
{
  lib,
  pkgs,
  ...
}: let
  port = 8889;
  python = pkgs.python3.withPackages (p: [p.trafilatura]);
in {
  systemd.services.reader = {
    description = "Web page reader";
    wantedBy = ["multi-user.target"];
    after = ["network.target"];
    environment.PORT = toString port;
    serviceConfig = {
      ExecStart = "${lib.getExe python} ${./reader.py}";
      Restart = "always";
      RestartSec = 5;
      DynamicUser = true;
      CapabilityBoundingSet = "";
      MemoryMax = "1G";
      NoNewPrivileges = true;
      ProtectHome = true;
      ProtectSystem = "strict";
    };
  };
  networking.firewall.allowedTCPPorts = [port];
}
