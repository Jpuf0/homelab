# LibreChat, with its database (MongoDB) and chat search (Meilisearch).
#
# It needs a copy of the API key from brontes. To copy it over (or update it):
#   ssh root@brontes cat /var/lib/secrets/llama-api-key | ssh root@calliope brontes-key
{
  config,
  lib,
  pkgs,
  ...
}: let
  secrets = "/var/lib/secrets"; # generated on first boot, apart from brontes-api-key
  qwen4 = {
    context = 131072; # what each chat gets on brontes
    prompt = 0;
    completion = 0;
  };
  # Searches and opens web pages from inside the sandbox (see hosts/steropes)
  search = "192.168.1.211:8888";
  reader = "192.168.1.211:8889";
in {
  services.librechat = {
    enable = true;
    enableLocalDB = true;
    meilisearch.enable = true;

    env = {
      FIRECRAWL_API_KEY = "none"; # ours doesn't need one, but LibreChat insists
      FIRECRAWL_API_URL = "http://${reader}";
      SEARXNG_INSTANCE_URL = "http://${search}";
      HOST = "127.0.0.1";
      ENDPOINTS = "custom,agents"; # hide OpenAI, Anthropic and so on
      ALLOW_REGISTRATION = false; # set to true to let someone else make an account
      ALLOW_SOCIAL_LOGIN = false;
      SCHEDULES_SINGLE_PROCESS = true; # schedules stay off unless it knows this is the only copy
    };

    credentials = {
      BRONTES_API_KEY = "${secrets}/brontes-api-key";
      CREDS_IV = "${secrets}/creds-iv";
      CREDS_KEY = "${secrets}/creds-key";
      JWT_REFRESH_SECRET = "${secrets}/jwt-refresh-secret";
      JWT_SECRET = "${secrets}/jwt-secret";
    };

    settings = {
      version = "1.3.17";
      webSearch = {
        searchProvider = "searxng";
        scraperProvider = "firecrawl"; # really reader.py
        rerankerType = "none";
        scraperTimeout = 15000;
        searxngSearchOptions.engines = ["google cse" "bing"]; # the others often refuse
        allowedAddresses = [search reader];
      };
      endpoints.custom = [
        {
          name = "brontes";
          apiKey = "\${BRONTES_API_KEY}";
          baseURL = "http://brontes:8080/v1";
          models = {
            default = ["qwen4-35b-a3b" "qwen4-uncensored"];
            fetch = true; # list whatever is downloaded
          };
          titleConvo = true;
          tokenConfig = {
            "qwen4-35b-a3b" = qwen4;
            "qwen4-uncensored" = qwen4;
          };
        }
      ];
    };
  };

  services.meilisearch.masterKeyFile = "${secrets}/meili-master-key";

  services.mongodb = {
    package = pkgs.mongodb-ce; # the normal one has to be compiled, which takes hours
    extraConfig = ''
      storage.wiredTiger.engineConfig.cacheSizeGB: 0.5
    '';
  };
  nixpkgs.config.allowUnfreePredicate = pkg: lib.getName pkg == "mongodb-ce";

  systemd.services.librechat = {
    after = ["mongodb.service" "chat-secrets.service"];
    wants = ["mongodb.service"];
    requires = ["chat-secrets.service"];
  };
  systemd.services.meilisearch = {
    after = ["chat-secrets.service"];
    requires = ["chat-secrets.service"];
  };

  systemd.services.chat-secrets = {
    description = "Generate LibreChat's secrets once";
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      UMask = "0077";
    };
    script = ''
      mkdir -p ${secrets}
      generate() {
        [ -s ${secrets}/"$1" ] || ${pkgs.openssl}/bin/openssl rand -hex "$2" > ${secrets}/"$1"
      }
      generate creds-key 32
      generate creds-iv 16
      generate jwt-secret 32
      generate jwt-refresh-secret 32
      generate meili-master-key 32
      touch ${secrets}/brontes-api-key # empty until you copy it over
    '';
  };

  environment.systemPackages = [
    (pkgs.writeShellScriptBin "brontes-key" ''
      umask 077
      cat > ${secrets}/brontes-api-key
      ${config.systemd.package}/bin/systemctl restart librechat
    '')
  ];
}
