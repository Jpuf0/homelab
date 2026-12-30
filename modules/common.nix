# Shared by every host in this flake, virtual or physical.
{...}: {
  services.openssh.enable = true;
  users.users.root.openssh.authorizedKeys.keys = [
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIZo10cNB5/5VE6P3fgbZ6qgpLMqqAXF4vmZdOVemMWa jpuf@noctis"
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKpom6+z56WOAfRgNAbE1OOXISP45tRrtwJxi7PLpc5+ jpuf@ghost"
  ];
  services.tailscale.enable = true;
  nix.settings.experimental-features = ["nix-command" "flakes"];
}
