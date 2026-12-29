# Download from the shared upstream caches instead of rebuilding.
{...}: let
  upstreams = import ./upstreams.nix;
in {
  nix.settings = {
    extra-substituters = map (u: u.url) upstreams;
    extra-trusted-public-keys = map (u: u.public_key) upstreams;
  };
}
