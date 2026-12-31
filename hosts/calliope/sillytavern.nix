# SillyTavern, for characters and roleplay. Its connection to brontes is set up on the
# page itself, and saved here with your chats and characters.
{config, ...}: {
  services.sillytavern = {
    enable = true;
    port = 8000; # on 127.0.0.1, so only serve.nix can reach it
    # The module's default is a file that doesn't exist
    configFile = "${config.services.sillytavern.package}/lib/node_modules/sillytavern/default/config.yaml";
  };

  systemd.services.sillytavern.environment = {
    SILLYTAVERN_BROWSERLAUNCH_ENABLED = "false";
    # It would block everything but 127.0.0.1, and Tailscale already decides who gets in
    SILLYTAVERN_WHITELISTMODE = "false";
  };
}
