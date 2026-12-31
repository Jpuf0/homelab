# SearXNG, a search engine that asks other search engines, and an MCP server that lets
# models use it and read web pages. LibreChat on calliope uses the search engine too.
{pkgs, ...}: let
  port = 8888;
  secretFile = "/var/lib/secrets/searxng.env";
in {
  services.searx = {
    enable = true;
    package = pkgs.searxng;
    environmentFile = secretFile;
    settings = {
      server = {
        bind_address = "0.0.0.0";
        inherit port;
        secret_key = "$SEARXNG_SECRET";
        limiter = false;
      };
      search.formats = ["html" "json"]; # models need json
    };
  };

  networking.firewall.allowedTCPPorts = [port];

  # `web-tools` is what brontes runs over SSH
  environment.systemPackages = [
    (pkgs.writeShellScriptBin "web-tools" ''
      export SEARXNG_URL=http://127.0.0.1:${toString port}
      exec ${pkgs.lib.getExe pkgs.mcp-searxng}
    '')
  ];

  systemd.services.searxng-secret = {
    description = "Generate SearXNG's secret key once";
    wantedBy = ["searx-init.service"];
    before = ["searx-init.service"];
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      UMask = "0077";
    };
    script = ''
      mkdir -p /var/lib/secrets
      [ -s ${secretFile} ] || echo "SEARXNG_SECRET=$(${pkgs.openssl}/bin/openssl rand -hex 32)" > ${secretFile}
    '';
  };
}
