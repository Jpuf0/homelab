# llama-server, reachable over Tailscale only. It lists every downloaded model and
# loads the one you ask for, one at a time. `model` downloads and deletes them.
{
  config,
  lib,
  pkgs,
  ...
}: let
  port = 8080;
  keyFile = "/var/lib/secrets/llama-api-key"; # generated on first boot

  # Settings for any 35B Qwen4
  qwen4 = {
    n-gpu-layers = 999;
    ctx-size = 4 * 131072; # shared out evenly between the slots
    parallel = 4;

    # Its n-gram table (20GB+) is too big for one card and for the RAM, so read it
    # from the SSD on demand.
    load-mode = "mmap";
    lazy-mode = "on";
    override-tensor = "per_layer_token_embd=CPU";

    temp = 1.0;
    top-p = 0.95;
    top-k = 20;
    min-p = 0.0;
  };

  presets = {
    # Used for every model, unless its own section below says otherwise
    "*" = {
      split-mode = "layer"; # best for x1 risers
      parallel = 1; # chats kept on the GPUs at once
      # The context size is left out, so each model gets as much as fits.

      # RAM use, sized for 8GB. The defaults (8192 and 32) could take 16GB between them.
      cache-ram = 2048; # MiB, for chats that don't fit in a slot
      ctx-checkpoints = 8; # rewind points per slot, about 63MB each for Qwen4

      dedup-cache-models = true; # don't list the models below twice
    };

    "qwen4-35b-a3b" =
      qwen4
      // {
        hf-repo = "unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL";
        load-on-startup = true;
      };

    "qwen4-uncensored" = qwen4 // {hf-repo = "HauhauCS/Qwen4-35B-A3B-Uncensored-HauhauCS-Balanced:Q6_K_P";};
  };
in {
  services.llama-cpp = {
    enable = true;
    package = pkgs.llama-cpp.override {cudaSupport = true;};
    settings = {
      host = "0.0.0.0"; # the firewall below only opens tailscale0
      inherit port;
      api-key-file = "%d/api-key";
      metrics = true;
      models-max = 1; # loading another model unloads the current one
      models-preset = pkgs.writeText "models.ini" (lib.generators.toINI {} presets);
      slot-save-path = "/var/lib/llama-cpp/contexts/"; # `ctx save` puts chats here
    };
  };

  systemd.services.llama-cpp = {
    wants = ["network-online.target"];
    after = ["network-online.target" "gpu-power-limit.service" "llama-api-key.service"];
    requires = ["llama-api-key.service"];
    # Lets argus show what's using the context. It also means anyone with the
    # API key can read the prompts of active chats through /slots.
    environment.LLAMA_SERVER_SLOTS_DEBUG = "1";
    serviceConfig = {
      LoadCredential = ["api-key:${keyFile}"];
      StateDirectory = lib.mkForce ["llama-cpp" "llama-cpp/contexts"];
    };
  };

  systemd.services.llama-api-key = {
    description = "Generate the llama-server API key once";
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      UMask = "0077";
    };
    script = ''
      mkdir -p "$(dirname ${keyFile})"
      [ -s ${keyFile} ] || ${pkgs.openssl}/bin/openssl rand -hex 32 > ${keyFile}
    '';
  };

  environment.systemPackages = let
    command = name:
      pkgs.writeShellApplication {
        inherit name;
        runtimeInputs = with pkgs; [curl jq util-linux];
        text = builtins.readFile (./. + "/${name}.sh");
      };
  in [
    (command "ctx") # save chats to the SSD and load them back
    (command "model") # download, load and delete models
    (pkgs.callPackage ../../pkgs/bench {llama-cpp = config.services.llama-cpp.package;}) # speed tests
  ];

  networking.firewall.interfaces.tailscale0.allowedTCPPorts = [port];
}
