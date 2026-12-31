# Lets the sandbox reach the internet, but nothing at home and nothing on Tailscale.
# Replies are fine, so SSH into it still works.
{lib, ...}: {
  # A public DNS server, so it doesn't need to talk to the router
  networking.nameservers = ["1.1.1.1" "9.9.9.9"];
  services.resolved.enable = false;
  networking.useHostResolvConf = lib.mkForce false;

  networking.nftables = {
    enable = true;
    tables.sandbox = {
      family = "inet";
      content = ''
        chain output {
          type filter hook output priority filter; policy accept;
          oif lo accept
          ct state established,related accept
          meta nfproto ipv6 reject
          ip daddr {
            0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 169.254.0.0/16, 172.16.0.0/12,
            192.168.0.0/16, 224.0.0.0/3
          } reject
        }
      '';
    };
  };
}
