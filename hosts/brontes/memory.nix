# A long-term memory for the models, kept by mcp-server-memory. cerberus shows it to them
# at the start of each chat, and checks anything they want to add or remove.
#
# It stays on this machine, as it can have personal things in it. Every change is saved in
# git, so `memory undo` can bring things back.
{
  lib,
  pkgs,
  ...
}: let
  file = "/var/lib/private/llama-cpp/memory/memory.jsonl"; # belongs to llama-server

  memory = pkgs.writeShellApplication {
    name = "memory";
    runtimeInputs = with pkgs; [coreutils diffutils git gnugrep jq nano];
    runtimeEnv = {
      FILE = file;
      GIT_DIR = "/var/lib/memory-history";
      GIT_WORK_TREE = dirOf file;
    };
    text = builtins.readFile ./memory.sh;
  };
in {
  brontes.mcpServers.memory = {
    # llama-server isn't allowed to make new code while it's running, and neither is
    # anything it starts, so node has to do without its compiler. It's fast enough.
    command = lib.getExe pkgs.nodejs;
    args = [
      "--jitless"
      "${pkgs.mcp-server-memory}/lib/node_modules/@modelcontextprotocol/servers/dist/index.js"
    ];
    env.MEMORY_FILE_PATH = "/var/lib/llama-cpp/memory/${baseNameOf file}"; # the same file, as llama-server sees it
  };

  # Save a copy whenever it changes
  systemd.paths.memory-history = {
    wantedBy = ["multi-user.target"];
    pathConfig.PathChanged = file;
  };
  systemd.services.memory-history = {
    description = "Save the models' memory in git";
    serviceConfig = {
      Type = "oneshot";
      ExecStart = "${memory}/bin/memory record";
      StateDirectory = "memory-history";
      StateDirectoryMode = "0700";
    };
  };

  environment.systemPackages = [memory];
}
