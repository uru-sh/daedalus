# An app that is only data, on: what the site chose for it goes to the plan,
# and what the plan says of it is made (../plan/nixos.nix). `settings` and
# `files` as the resolver takes them, `secrets` as its manifest names them.
{ config, lib }:
{
  id,
  settings,
  files,
  secrets,
  logo,
  asset,
}:
let
  inherit (config) fleet;
  inherit (config._module.args)
    mkDotenvSecret
    mkRootlessContainer
    mkSecretRender
    pkgs
    ;
  runner = import ../plan/nixos.nix { inherit lib; };
in
lib.mkMerge [
  {
    fleet.planned.${id} = {
      inherit files settings;
      entered = lib.attrNames (
        lib.filterAttrs (
          name: s:
          s.source == "entered" && builtins.pathExists (fleet.site.moduleVault + "/${id}/${name}.sops")
        ) secrets
      );
    };
  }
  (runner.render {
    inherit
      asset
      logo
      mkRootlessContainer
      mkDotenvSecret
      mkSecretRender
      pkgs
      ;
    memory = import ../plan/memory.nix config;
    mailPassword = config.sops.secrets."mail-relay-password".path;
    database = fleet.appDatabases.${id}.envFile;
    attached =
      run: map (spec: lib.head (lib.splitString ":" spec)) fleet.networkRuns.${run}.attachments;
    clientLogo = name: fleet.ssoClients.${name}.logo;
    inherit (import ./here.nix { inherit lib fleet; }) placeOf;
    inherit (fleet) machineState;
    inherit (fleet.allocations) subnet;
    front = fleet.front.apps;
    peer =
      run: to:
      let
        link = fleet.networkPlan.${run}.peers.${to.run} or null;
        inherit (link) address;
      in
      # A private link where there is one, else the bridge they share.
      if link == null then
        {
          host = to.run;
          inherit (to) port;
        }
      else
        assert address.protocol == "tcp";
        {
          inherit (address) host port;
        };
    proxy =
      bridge:
      let
        comes = network: fleet.ownNetworkPlan.joins ? ${network}.${fleet.offers.door.run or ""};
      in
      fleet.bridgeSubnets.${
        lib.findFirst comes bridge [
          "own-${id}"
          "out-${id}"
        ]
      }
        or (throw "${id} asks for home.proxy, and its network ${bridge} has no subnet of its own. Say one (`subnet`).");
    secretPath = name: config.sops.secrets.${name}.path;
    vault = fleet.site.moduleVault;
  } id fleet.plans.${config.networking.hostName}.apps.${id})
]
