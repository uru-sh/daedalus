# When an app's folder is gone, all of it is but its data: the cache it can make
# again, and its images no other app uses. NixOS stops the app by itself and
# leaves both. A computer without NixOS does the same in
# agent/src/node/containers/goes.rs (`forget`).
#
# The configuration cannot name an app it no longer has. So each start writes
# down what the apps of today have here, and the next one reads it: of whoever
# is not an app any more, that goes. One that is only off keeps everything.
#
# The network of an app's parts (parts/parts.nix) goes here too, also of one that
# is off. Its own unit asks for that as it stops, but a switch asks for one stop
# after the other, so its containers may still run then. This starts when all
# that the switch stops has stopped.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  inherit (config) fleet;
  inherit (fleet) appsUser;
  inherit (import ../lib/manifest/folders.nix { inherit lib; }) folders;
  apps = lib.filterAttrs (_: m: m.kind == "app") fleet.moduleDefinitions;
  cached = m: lib.any (f: f.kind == "cache" && !(f ? owner)) (lib.attrValues (folders m));
  images =
    m:
    lib.concatMap (c: lib.optional (fleet.images ? ${c.pin or ""}) fleet.images.${c.pin}) (
      lib.attrValues (m.components or { })
    );
  has = lib.concatLists (
    lib.mapAttrsToList (
      id: m: lib.optional (cached m) "${id}\tcache\t" ++ map (image: "${id}\timage\t${image}") (images m)
    ) apps
  );
  # Every folder somebody uses, also of an app that is gone: a place outlives it.
  # One around all caches counts only where a person chose it for their data.
  volumes = lib.concatMap (c: map (v: lib.head (lib.splitString ":" v)) c.volumes) (
    lib.attrValues config.virtualisation.oci-containers.containers
  );
  chosen = lib.concatMap (p: lib.optional (p.at != null) p.at) (
    lib.concatMap lib.attrValues (lib.attrValues fleet.places)
  );
  own = at: lib.hasPrefix "/" at && !lib.hasPrefix builtins.storeDir at;
  around = at: lib.hasPrefix "${at}/" "${fleet.stateRoot}/cache/";
  used = chosen ++ lib.filter (at: own at && !around at) (volumes ++ lib.attrNames fleet.statePaths);
  networks = map (n: "${lib.head (lib.splitString ":" n)}-net") (
    lib.concatLists (lib.attrValues fleet.ownNetworkPlan.attachments)
  );
  lines = name: all: pkgs.writeText name (lib.concatMapStrings (l: "${l}\n") (lib.unique all));
in
{
  config.fleet.monitoredJobs.apps-gone = { };
  config.systemd.services.apps-gone = {
    description = "Remove the cache, the images and the networks of apps that are gone";
    wantedBy = [ "multi-user.target" ];
    wants = [ "podman-rootless-ready.service" ];
    after = [ "podman-rootless-ready.service" ];
    # A disk that is not there is no empty one.
    unitConfig.RequiresMountsFor = [
      fleet.stateRoot
      appsUser.home
    ];
    path = [
      pkgs.podman
      pkgs.util-linux
    ];
    environment = {
      ROOT = fleet.stateRoot;
      APPS = lines "known" (lib.attrNames apps);
      HAS = lines "has" has;
      USED = lines "used" used;
      NETWORKS = lines "networks" networks;
      APPS_USER = appsUser.user;
      APPS_GROUP = appsUser.group;
      APPS_HOME = appsUser.home;
      APPS_RUN = appsUser.runtimeDir;
    };
    serviceConfig = {
      Type = "oneshot";
      RemainAfterExit = true;
      StateDirectory = "apps-gone";
      # An argument: `kept` is read from every unit's environment.
      ExecStart = "${pkgs.runtimeShell} ${./assets/apps-gone.sh} ${lines "kept" fleet.imageRetention.kept}";
    };
  };
}
