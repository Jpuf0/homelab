{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    circus.url = "github:manic-systems/circus";
    disko = {
      url = "github:nix-community/disko";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    nix-index-database = {
      url = "github:nix-community/nix-index-database"; # which package has which command
      inputs.nixpkgs.follows = "nixpkgs";
    };
    argus = {
      url = "git+ssh://git@github.com/Jpuf0/argus";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = {
    nixpkgs,
    circus,
    disko,
    argus,
    nix-index-database,
    ...
  }: {
    nixosConfigurations = {
      circus = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [
          circus.nixosModules.circus
          ./hosts/circus/configuration.nix
        ];
      };

      brontes = nixpkgs.lib.nixosSystem {
        modules = [
          disko.nixosModules.disko
          argus.nixosModules.default
          ./hosts/brontes/configuration.nix
        ];
      };

      steropes = nixpkgs.lib.nixosSystem {
        specialArgs = {inherit nix-index-database;};
        modules = [./hosts/steropes/configuration.nix];
      };

      calliope = nixpkgs.lib.nixosSystem {
        modules = [./hosts/calliope/configuration.nix];
      };
    };
  };
}
