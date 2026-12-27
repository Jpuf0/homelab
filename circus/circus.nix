# Circus: Nix CI with a built-in binary cache.
# Secrets live on the VM in /var/lib/secrets (root-only, never in the Nix store):
#   circus-signing-key     Nix signing key for the cache
#   circus-admin-key       admin API key (dashboard login / circusctl)
#   circus-admin-password  password for the "admin" user
{...}: let
  # The caches your machines already use (from nixos-config's substituters.nix).
  # Circus builds pull from these instead of rebuilding.
  upstreams = [
    {
      url = "https://cache.nixos.org";
      public_key = "cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=";
    }
    {
      url = "https://cache.nixos-cuda.org";
      public_key = "cache.nixos-cuda.org:74DUi4Ye579gUqzH4ziL9IyiJBlDpMRn9MBN8oNan9M=";
    }
    {
      url = "https://ezkea.cachix.org";
      public_key = "ezkea.cachix.org-1:ioBmUbJTZIKsHmWWXPe1FSFbeVe+afhfgqgTSNd34eI=";
    }
    {
      url = "https://hyprland.cachix.org";
      public_key = "hyprland.cachix.org-1:a7pgxzMz7+chwVL3/pzj6jIBMioiJM7ypFP8PwtkuGc=";
    }
    {
      url = "https://nix-community.cachix.org";
      public_key = "nix-community.cachix.org-1:mB9FSh9qf2dCimDSUo8Zy7bkq5CX+/rkCWyvRCYg3Fs=";
    }
    {
      url = "https://nix-gaming.cachix.org";
      public_key = "nix-gaming.cachix.org-1:nbjlureqMbRAxR1gJ/f3hxemL9svXaZF/Ees8vCUUs4=";
    }
    {
      url = "https://cache.numtide.com";
      public_key = "niks3.numtide.com-1:DTx8wZduET09hRmMtKdQDxNNthLQETkc/yaX7M4qK0g=";
    }
  ];
in {
  services.circus = {
    enable = true;
    server.enable = true;
    evaluator.enable = true;
    queueRunner.enable = true;

    settings = {
      server = {
        host = "0.0.0.0";
        port = 3000;
      };

      # Circus evaluates in restricted mode and only allows URLs found in flake.lock.
      # llm-agents' autolith package fetches its source with builtins.fetchTree at
      # evaluation time, which isn't in any lock, so allow it (and its crane) here.
      evaluator.allowed_uris = [
        "github:lambda-symbolics/autolith"
        "github:ipetkov/crane"
      ];

      # Only keep the latest successful build of each job; older outputs can be
      # garbage-collected instead of piling up after nixpkgs updates.
      gc.keep_successful_builds = 1;

      signing = {
        enabled = true;
        key_file = "/var/lib/secrets/circus-signing-key";
        public_key = "circus.home.jpuf.xyz-1:UWRid0qBvh1yxfKhRP62BBsEukvn3v+5f9xUFSAFsWM=";
      };

      cache = {
        enabled = true;
        cache_url = "https://circus.home.jpuf.xyz/nix-cache";
        inherit upstreams;
      };

      declarative = {
        users = [
          {
            username = "admin";
            email = "jpuf@jpuf.xyz";
            password_file = "/var/lib/secrets/circus-admin-password";
            role = "admin";
          }
        ];
        api_keys = [
          {
            name = "admin";
            key_file = "/var/lib/secrets/circus-admin-key";
            role = "admin";
          }
        ];
        projects = [
          {
            name = "nixos-config";
            repository_url = "https://github.com/jpuf0/nixos-config";
            jobsets = [
              {
                name = "ghost";
                nix_expression = "nixosConfigurations.ghost";
                branch = "mistress";
                only_build_latest = true;
              }
              {
                name = "noctis";
                nix_expression = "nixosConfigurations.noctis";
                branch = "mistress";
                only_build_latest = true;
              }
            ];
          }
        ];
      };
    };
  };

  networking.firewall.allowedTCPPorts = [3000];

  # Let builds on this VM download from the same caches instead of rebuilding.
  nix.settings = {
    extra-substituters = map (u: u.url) upstreams;
    extra-trusted-public-keys = map (u: u.public_key) upstreams;
    # Clean up automatically when the disk gets tight.
    min-free = 10 * 1024 * 1024 * 1024;
    max-free = 30 * 1024 * 1024 * 1024;
  };
}
