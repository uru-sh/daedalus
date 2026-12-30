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
    # The last name, so the last one copied: when it is read, the others are.
    fleet.traefikRawRules."zz-own-networks.yml" = builtins.toJSON (
      import ./own-networks-rules.nix {
        inherit (cfg) fromClosed;
        inherit (cfg.ownNetworkPlan) refused;
        signIn = lib.head (lib.splitString "/" (lib.removePrefix "https://" cfg.sso.issuerUrl) ++ [ "" ]);
      }
    );
  };
}
