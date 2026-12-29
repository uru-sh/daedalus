# A home without a domain (card 10.5). No name of it is known outside this
# computer, so the proxy can neither prove who it is nor sign anybody in for an
# app. Until it has a domain:
#
#   - every app that is a folder and leaves the sign-in to the home is opened
#     through Daedalus (front/front.nix), under a name that each computer and
#     phone of the home has. Not one that is told who came: that takes the proxy;
#   - the home's own pages have such a name as well, and the controller is told
#     so (`DAEDALUS_NO_DOMAIN`, stacks/daedalus/controller.nix);
#   - this computer itself finds the name behind the proxy.
#
# With a domain, all of it is behind the proxy like the rest.
{
  config,
  lib,
  ...
}:
let
  inherit (config) fleet;
  opens =
    id: app:
    let
      web = app.manifest.services.web or { };
    in
    fleet.modules.${id}.enable
    && (web.allowPublic or false)
    && (web.signedInAs or null) == null
    && removeAttrs app.unmet fleet.done == { };
  on = lib.attrNames (lib.filterAttrs opens fleet.folders.index.apps);
  # From its name, so its port stays when another app comes or goes, but for the
  # rare one whose number is taken.
  number = id: lib.mod (lib.fromHexString (lib.substring 0 6 (builtins.hashString "sha256" id))) 900;
  free = taken: n: if lib.elem n taken then free taken (lib.mod (n + 1) 900) else n;
  ports = lib.foldl' (all: id: all // { ${id} = free (lib.attrValues all) (number id); }) { } on;
in
{
  options.fleet.noDomain = lib.mkOption {
    type = lib.types.bool;
    readOnly = true;
    # What agent/init writes until the owner has a domain (RFC 8375).
    default = fleet.baseDomain == "home.arpa";
    description = "Whether this home has no domain yet.";
  };

  config = lib.mkIf fleet.noDomain {
    fleet.front.apps = lib.mapAttrs (_: n: lib.mkDefault (18100 + n)) ports;
    networking.hosts.${fleet.lanIp} = [ fleet.webApps.daedalus.hostname ];
  };
}
