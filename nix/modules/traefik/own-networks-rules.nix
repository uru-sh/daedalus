# The rules of own-networks.nix, as Traefik reads them.
{
  # platform/own-networks/from-closed.nix, or null where no app is closed.
  fromClosed,
  # The sign-in's name, or "".
  signIn,
}:
let
  router = {
    rule = "(${fromClosed})${if signIn == "" then "" else " && !Host(`${signIn}`)"}";
    priority = 1000000;
    service = "noop@internal";
    middlewares = [ "own-networks-nobody" ];
  };
  numbers.own-networks-numbers = {
    entryPoints = [ "traefik" ];
    rule = "PathPrefix(`/metrics`)";
    service = "prometheus@internal";
  };
  refused = {
    own-networks = router // {
      entryPoints = [
        "web"
        "cfweb"
        "traefik"
      ];
    };
    own-networks-tls = router // {
      entryPoints = [ "websecure" ];
      # Traefik takes a page's own options by its name, before any rule.
      tls = { };
    };
  };
in
{
  http = {
    routers = numbers // (if fromClosed == null then { } else refused);
    middlewares.own-networks-nobody.ipAllowList.sourceRange = [ "255.255.255.255/32" ];
  };
}
