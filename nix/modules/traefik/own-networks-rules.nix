# The rules of own-networks.nix, as Traefik reads them.
{
  # platform/own-networks/from-closed.nix, or null where no app is closed.
  fromClosed,
  # The ranges in it, each `10.1.2.0/24`.
  refused,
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
  # Who starts such an app asks for this name, which is no page's, to know that
  # these rules are read (`refused` in platform/own-networks/own-networks.sh).
  asked = router // {
    entryPoints = [ "cfweb" ];
    rule = builtins.concatStringsSep " || " (
      map (r: "Host(`${builtins.head (builtins.split "/" r)}`)") refused
    );
  };
  nobody = {
    own-networks-asked = asked;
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
    routers = numbers // (if fromClosed == null then { } else nobody);
    middlewares.own-networks-nobody.ipAllowList.sourceRange = [ "255.255.255.255/32" ];
  };
}
