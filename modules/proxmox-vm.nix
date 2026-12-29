# Only for VMs on Proxmox: this sets up the VM's disk and bootloader.
# Set cores, memory and name per host with proxmox.qemuConf.
{modulesPath, ...}: {
  imports = [(modulesPath + "/virtualisation/proxmox-image.nix")];

  proxmox.cloudInit.enable = false; # defaults to on and expects a local-lvm storage
}
