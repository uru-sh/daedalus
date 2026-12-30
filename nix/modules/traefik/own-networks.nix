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
    assertions = [
      {
        assertion =
          lib.last (
            lib.sort lib.lessThan (
              lib.attrNames cfg.traefikRawRules ++ map (n: "${n}.yml") (lib.attrNames cfg.traefikRoutes)
            )
          ) == "zz-own-networks.yml";
        message = "A rule of Traefik has a name that comes after zz-own-networks.yml, which has to be the last. Give it another name.";
      }
    ];
    fleet.traefikRawRules."zz-own-networks.yml" = builtins.toJSON (
      import ./own-networks-rules.nix {
        inherit (cfg) fromClosed;
        inherit (cfg.ownNetworkPlan) refused;
        signIn = lib.head (lib.splitString "/" (lib.removePrefix "https://" cfg.sso.issuerUrl) ++ [ "" ]);
      }
    );
  };
}
