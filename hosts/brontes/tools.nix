# Tools for the models: web search, reading web pages, files and a shell.
#
# None of this runs on this machine. It all goes over SSH to steropes, a sandbox on
# Proxmox that can't reach anything else at home (see hosts/steropes).
{
  config,
  lib,
  pkgs,
  ...
}: let
  sandbox = "agent@steropes";
  # Made with ssh-keygen. If it's ever remade, put the new .pub in hosts/steropes.
  keyFile = "/var/lib/secrets/steropes-ssh-key";
in {
  options.brontes.mcpServers = lib.mkOption {
    type = lib.types.attrsOf lib.types.attrs;
    default = {};
    description = "MCP servers for llama-server to run, by name.";
  };

  config = {
    # Add more MCP servers like this one. Anything that goes online should run on the
    # sandbox too, by using ssh.
    brontes.mcpServers.web = {
      command = lib.getExe pkgs.openssh;
      args = [sandbox "web-tools"];
      timeout_ms = 60000;
    };

    services.llama-cpp.settings = {
      tools = "all";
      tools-runtime = "ssh:${sandbox}";
      mcp-servers-config = pkgs.writeText "mcp-servers.json" (builtins.toJSON {
        inherit (config.brontes) mcpServers;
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
  };
}
