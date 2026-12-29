# Qwen4 35B-A3B on llama-server, reachable over Tailscale only.
{
  lib,
  pkgs,
  ...
}: let
  port = 8080;
  slots = 4; # chats kept on the GPUs at once
  contextPerSlot = 131072;
  keyFile = "/var/lib/secrets/llama-api-key"; # generated on first boot
in {
  services.llama-cpp = {
    enable = true;
    package = pkgs.llama-cpp.override {cudaSupport = true;};
    settings = {
      host = "0.0.0.0"; # the firewall below only opens tailscale0
      inherit port;
      api-key-file = "%d/api-key";

      hf-repo = "unsloth/Qwen4-35B-A3B-GGUF:UD-Q6_K_XL";
      alias = "qwen4-35b-a3b";

      # All layers on the GPUs, split by layer because the risers are x1.
      n-gpu-layers = 999;
      split-mode = "layer";
      ctx-size = slots * contextPerSlot; # shared out evenly between the slots
      parallel = slots;

      # By default llama-server would use up to 8GB of RAM for chats that don't fit
      # in a slot, and another 8GB for rewind points (63MB each, 32 per slot). With
      # 4GB of RAM that all ends up in swap. Raise these if the rig gets more RAM.
      cache-ram = 0;
      ctx-checkpoints = 4;
      # `ctx save` puts chats here
      slot-save-path = "/var/lib/llama-cpp/contexts/";

      # Qwen4's n-gram table (20GB+ here) is too big for one card and for 4GB of RAM,
      # so read it from the SSD on demand.
      load-mode = "mmap";
      lazy-mode = "on";
      override-tensor = "per_layer_token_embd=CPU";

      temp = 1.0;
      top-p = 0.95;
      top-k = 20;
      min-p = 0.0;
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
      LoadCredential = "api-key:${keyFile}";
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

  # `ctx`: save chats to the SSD and load them back
  environment.systemPackages = [
    (pkgs.writeShellApplication {
      name = "ctx";
      runtimeInputs = with pkgs; [curl jq util-linux];
      text = builtins.readFile ./ctx.sh;
    })
  ];

  networking.firewall.interfaces.tailscale0.allowedTCPPorts = [port];
}
