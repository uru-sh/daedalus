# An app that says it needs no internet is on Traefik's network and could ask
# it for any page of the home. It gets the sign-in and no other
# (platform/own-networks/).
{ config, lib, ... }:
let
  cfg = config.fleet;
  signIn = lib.head (lib.splitString "/" (lib.removePrefix "https://" cfg.sso.issuerUrl) ++ [ "" ]);
  router = {
    rule = "(${cfg.fromClosed})${lib.optionalString (signIn != "") " && !Host(`${signIn}`)"}";
    priority = 1000000;
    service = "noop@internal";
    middlewares = [ "own-networks-nobody" ];
  };
in
{
  fleet.traefikRawRules."own-networks.yml" =
    lib.mkIf (cfg.modules.traefik.enable && cfg.fromClosed != null)
      (
        builtins.toJSON {
          http = {
            routers = {
              own-networks = router // {
                entryPoints = [
                  "web"
                  "cfweb"
                  "traefik"
                ];
              };
              own-networks-tls = router // {
                entryPoints = [ "websecure" ];
                tls.options = "tls-opts@file";
              };
            };
            middlewares.own-networks-nobody.ipAllowList.sourceRange = [ "255.255.255.255/32" ];
          };
        }
      );
}
