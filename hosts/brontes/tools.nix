# Tools for the models: web search, reading web pages, files and a shell.
#
# None of it runs on this machine. It all goes over SSH to steropes, a sandbox on
# Proxmox that can't reach anything else at home (see hosts/steropes).
{
  lib,
  pkgs,
  ...
}: let
  sandbox = "agent@steropes";
  # Made with ssh-keygen. If it's ever remade, put the new .pub in hosts/steropes.
  keyFile = "/var/lib/secrets/steropes-ssh-key";
in {
  services.llama-cpp.settings = {
    tools = "all";
    tools-runtime = "ssh:${sandbox}";
    mcp-servers-config = pkgs.writeText "mcp-servers.json" (builtins.toJSON {
      # Add more MCP servers here. Run them on the sandbox too, by using ssh like this one.
      mcpServers.web = {
        command = lib.getExe pkgs.openssh;
        args = [sandbox "web-tools"];
        timeout_ms = 60000;
      };
    });
  };

  systemd.services.llama-cpp = {
    path = [pkgs.openssh];
    serviceConfig.LoadCredential = ["steropes-ssh-key:${keyFile}"];
  };

  programs.ssh = {
    extraConfig = ''
      Host steropes
        HostName 192.168.1.211
        IdentityFile /run/credentials/llama-cpp.service/steropes-ssh-key
        IdentitiesOnly yes
        BatchMode yes
        ConnectTimeout 5
    '';
    knownHosts.steropes = {
      hostNames = ["steropes" "192.168.1.211"];
      publicKey = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIDQ7e7MZJLAAPOU9yON3jiw70wl35LUh/P3lw0WxMwQ";
    };
  };
}
