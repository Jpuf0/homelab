# Only for containers (LXC) on Proxmox. Proxmox sets their name, IP address and
# size, so those are chosen when you create the container.
{modulesPath, ...}: {
  imports = [(modulesPath + "/virtualisation/proxmox-lxc.nix")];

  nixpkgs.hostPlatform = "x86_64-linux";
}
