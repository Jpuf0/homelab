# Puts the chat pages on Tailscale with HTTPS. Logins, copy buttons and the microphone
# don't all work without it.
{
  config,
  lib,
  ...
}: let
  tailscale = lib.getExe config.services.tailscale.package;
in {
  systemd.services.tailscale-serve = {
    description = "Share the chat pages on Tailscale";
    wantedBy = ["multi-user.target"];
    after = ["tailscaled.service"];
    requires = ["tailscaled.service"];
    startLimitIntervalSec = 0; # keep trying until it's logged in to Tailscale
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      Restart = "on-failure";
      RestartSec = 15;
      TimeoutStartSec = 30;
    };
    script = ''
      ${tailscale} serve --bg --https=443 http://127.0.0.1:${config.services.librechat.env.PORT}
      ${tailscale} serve --bg --https=8443 http://127.0.0.1:${toString config.services.sillytavern.port}
    '';
  };
}
