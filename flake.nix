{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
  };

  outputs = {nixpkgs, ...}: {
    nixosConfigurations = {
      circus = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [./circus/configuration.nix];
      };
    };
  };
}
