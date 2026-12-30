# An app that says it needs no internet is on Traefik's network and could ask
# it for any page of the home. It gets the sign-in and no other
# (platform/own-networks/).
{ config, lib, ... }:
let
  cfg = config.fleet;
in
{
  config = lib.mkIf (cfg.modules.traefik.enable && cfg.ownNetworks) {
    # Traefik's own route to its numbers comes before every rule. So they get
    # one of ours, which the rule for closed apps comes before.
    virtualisation.oci-containers.containers.traefik.cmd = [
      "--metrics.prometheus.manualRouting=true"
    ];
    fleet.traefikRawRules."own-networks.yml" = builtins.toJSON (
      import ./own-networks-rules.nix {
        inherit (cfg) fromClosed;
        signIn = lib.head (lib.splitString "/" (lib.removePrefix "https://" cfg.sso.issuerUrl) ++ [ "" ]);
      }
    );
  };
}
