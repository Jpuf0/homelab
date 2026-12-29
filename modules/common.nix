# Shared by every host in this flake, virtual or physical.
{...}: {
  services.openssh.enable = true;
  users.users.root.openssh.authorizedKeys.keys = ["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIZo10cNB5/5VE6P3fgbZ6qgpLMqqAXF4vmZdOVemMWa jpuf@jpuf.xyz"];
  services.tailscale.enable = true;
  nix.settings.experimental-features = ["nix-command" "flakes"];
}
