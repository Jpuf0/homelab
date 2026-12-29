# The argus dashboard on the rig's monitor. Ctrl+Alt+F2 for a normal login.
{pkgs, ...}: {
  services.argus = {
    enable = true;
    apiKeyFile = "/var/lib/secrets/llama-api-key";
  };
  # It needs the key, which is generated on first boot.
  systemd.services.argus = {
    requires = ["llama-api-key.service"];
    after = ["llama-api-key.service"];
  };

  # Big text (120x33 characters at 1080p). ter-i24b fits more on screen.
  console = {
    packages = [pkgs.terminus_font];
    font = "ter-i32b";
    earlySetup = true;
  };
  # Load the monitor's graphics driver first. If it loads later, it resets the font.
  boot.initrd.kernelModules = ["i915"];
  boot.consoleLogLevel = 3; # keep kernel chatter off the dashboard
}
