# Stops the models filling up the disk. Every hour it deletes old projects, and if space
# is running low it clears out more. Anything in ~/keep is left alone.
{pkgs, ...}: let
  tidy = pkgs.writeShellApplication {
    name = "tidy";
    runtimeInputs = with pkgs; [coreutils findutils nix];
    text = builtins.readFile ./tidy.sh;
  };
in {
  systemd.services.tidy = {
    description = "Clear out old projects";
    environment = {
      MAX_AGE_DAYS = "14"; # delete projects nobody's touched for this long
      LOW_SPACE_GB = "6"; # clear out more when there's less than this free
    };
    serviceConfig = {
      Type = "oneshot";
      User = "agent";
      ExecStart = "${tidy}/bin/tidy";
    };
  };
  systemd.timers.tidy = {
    wantedBy = ["timers.target"];
    timerConfig = {
      OnCalendar = "hourly";
      Persistent = true;
    };
  };

  # Once a week, drop every borrowed package that isn't being used right now
  nix.gc = {
    automatic = true;
    dates = "weekly";
    options = "--delete-older-than 14d";
  };
  # And make room if a download is about to fill the disk
  nix.settings = {
    min-free = 3 * 1024 * 1024 * 1024;
    max-free = 6 * 1024 * 1024 * 1024;
  };
  services.journald.settings.Journal.SystemMaxUse = "200M";
}
