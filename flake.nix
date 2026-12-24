{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    circus.url = "github:manic-systems/circus";
  };

  outputs = {
    nixpkgs,
    circus,
    ...
  }: {
    nixosConfigurations = {
      circus = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          circus.nixosModules.circus
          ./circus/configuration.nix
          ./circus/circus.nix
        ];
      };
    };
  };
}
