# Every app on a network of its own (platform/own-networks/), on a whole host:
# who is on which, who has a way out, and that an app that comes changes no
# unit of the door, the ways in or the database. The scripts behind it run on a
# real podman in own-networks.sh and in the proof `own-networks`.
{ pkgs, host }:
let
  inherit (pkgs) lib;
  foldersIn = import ../../lib/manifest/folders-in.nix { inherit lib; };
  folderModule = app: import ../../lib/manifest/folder.nix app lib;
  bridgeOf = s: lib.head (lib.splitString ":" s);
  pin = name: "example.org/${name}:1@sha256:${lib.concatStrings (lib.replicate 64 "0")}";
  with' = modules: (host.extendModules { inherit modules; }).config;
  # ./quiet, which says that it needs no internet.
  ours = foldersIn { root = ./.; };
  quiet = map folderModule ours.apps ++ [
    {
      fleet.folders.own = lib.mkAfter [ ours.source ];
      fleet.modules.quiet.enable = true;
      fleet.images.quiet = pin "quiet";
    }
  ];
  # One that calls it, and does or does not say so.
  caller = asks: [
    (
      { mkRootlessContainer, ... }:
      {
        fleet.networkRuns.caller = {
          inherit asks;
          attachments = [ door ];
        };
        virtualisation.oci-containers.containers.caller = mkRootlessContainer {
          image = pin "caller";
          environment.QUIET = "http://quiet:8080";
        };
      }
    )
  ];
  before = host.config;
  after = with' quiet;
  off = with' (quiet ++ [ { fleet.ownNetworks = false; } ]);
  failures = c: map (a: a.message) (lib.filter (a: !a.assertion) c.assertions);
  on = c: run: map bridgeOf c.fleet.ownNetworkPlan.attachments.${run};
  joins = c: c.fleet.ownNetworkPlan.joins;
  text = c: unit: c.systemd.units."${unit}.service".text;
  makes = c: network: c.systemd.services."podman-network-${network}-net".serviceConfig.ExecStart;
  apps = c: lib.filter (id: !lib.elem id c.fleet.homeRuns) (lib.attrNames c.fleet.networkRuns);
  shared = c: lib.attrNames c.fleet.sharedBridges;
  hosts = map (id: "podman-${id}") (
    lib.filter (id: before.systemd.units ? "podman-${id}.service") before.fleet.homeRuns
  );
  # Those who come to no app: the ways in and the sign-in among them.
  stays = lib.filter (
    id:
    !lib.any (hosts: hosts ? ${id}) (lib.attrValues (joins after))
    && !lib.elem id (lib.concatLists (lib.attrValues after.fleet.sharedBridges))
  ) (lib.filter (id: before.systemd.units ? "podman-${id}.service") after.fleet.homeRuns);
  changed = a: b: lib.filter (u: text a u != text b u) hosts;
  # Who lists the apps: what watches them.
  lists = changed (with' [ { fleet.ownNetworks = false; } ]) off;
  door = before.fleet.offers.ingress.run;
  database = before.fleet.offers.database.run;
in
assert lib.assertMsg (failures after == [ ]) (toString (failures after));
# No app is on a network that others share.
assert lib.all (id: !lib.any (b: lib.elem b (shared after)) (on after id)) (
  lib.filter (id: after.fleet.networkRuns.${id}.attachments != [ ]) (apps after)
);
# On its own alone, which has no way out; the door comes to it, at its place.
assert on after "quiet" == [ "own-quiet" ];
assert lib.hasInfix " --internal " (makes after "own-quiet");
assert lib.attrNames (joins after).own-quiet == [ door ];
assert lib.hasInfix
  "join own-quiet-net ${door} ${lib.removeSuffix "0/24" after.fleet.bridgeSubnets.own-quiet}254 "
  after.environment.etc."daedalus/own-networks".text;
# One that says nothing has a network with a way out, where it is alone.
assert
  on (with' (caller [ ])) "caller" == [
    "out-caller"
    "own-caller"
  ];
assert
  let
    made = makes (with' (caller [ ])) "out-caller";
  in
  lib.hasInfix " --opt=isolate=true " made && !lib.hasInfix " --internal " made;
# It is held back before it runs.
assert lib.all
  (
    phase:
    lib.any (lib.hasSuffix "own-networks shut")
      after.systemd.services.podman-quiet.serviceConfig.${phase}
  )
  [
    "ExecStartPre"
    "ExecStartPost"
  ];
# The door gives it the sign-in and nothing else of the home.
assert lib.hasInfix after.fleet.bridgeSubnets.own-quiet after.fleet.fromClosed;
assert before.fleet.fromClosed == null;
# An app that comes, or goes, restarts nobody for its network, but who lists the
# apps, as it does without this.
assert lib.elem "podman-${door}" hosts && lib.elem "podman-${database}" hosts;
assert
  let
    moved = lib.subtractLists lists (changed before after);
  in
  lib.assertMsg (moved == [ ]) "An app that comes restarts ${toString moved}.";
assert lib.all (id: text before "podman-${id}" == text after "podman-${id}") [
  door
  database
];
# Nor does the change itself touch a way in.
assert
  let
    moved = lib.intersectLists (map (id: "podman-${id}") stays) (
      lib.subtractLists lists (changed off after)
    );
  in
  lib.assertMsg (
    lib.length stays >= 4 && moved == [ ]
  ) "Of ${toString stays}, it restarts ${toString moved}.";
# Off, it is what each app declares, and the promise is said not to be kept.
assert
  off.fleet.ownNetworkPlan.attachments == lib.mapAttrs (_: r: r.attachments) off.fleet.networkPlan;
assert
  !lib.any (u: lib.hasPrefix "podman-network-own-" u || lib.hasPrefix "podman-network-out-" u) (
    lib.attrNames off.systemd.units
  );
assert lib.any (
  w: lib.hasInfix "quiet: says it needs no internet, and nothing holds it back" w
) off.warnings;
# Who calls another app says so, or the host is not built.
assert lib.any (lib.hasInfix "caller calls quiet") (failures (with' (quiet ++ caller [ ])));
# They meet on a network of the two, so one that is asked too does not meet it.
assert
  let
    c = with' (
      quiet
      ++ caller [
        "quiet"
        "other"
      ]
      ++ [
        (
          { mkRootlessContainer, ... }:
          {
            fleet.networkRuns.other.attachments = [ door ];
            virtualisation.oci-containers.containers.other = mkRootlessContainer { image = pin "other"; };
          }
        )
      ]
    );
    of = id: on c id ++ lib.attrNames (lib.filterAttrs (_: hosts: hosts ? ${id}) (joins c));
    both = a: b: lib.intersectLists (of a) (of b);
  in
  failures c == [ ]
  && both "caller" "quiet" == [ "link-caller-quiet" ]
  && both "caller" "other" == [ "link-caller-other" ]
  && both "quiet" "other" == [ ]
  && lib.hasInfix " --internal " (makes c "link-caller-quiet")
  &&
    lib.hasInfix "net link-caller-quiet-net ${c.fleet.bridgeSubnets.link-caller-quiet}\n"
      c.environment.etc."daedalus/own-networks".text;
# One that offers tools to assistants had a network with who hands them on, and
# that one has the internet: it comes to the app's own instead.
assert
  let
    c = with' (
      caller [ ]
      ++ [
        (
          { mkRootlessContainer, ... }:
          {
            fleet.networkRuns = lib.genAttrs [ "tools" "caller" ] (run: {
              internet = run == "caller";
              asks = lib.optional (run == "caller") "tools";
              attachments = [ "link" ];
            });
            fleet.privateBridges.link = "tools";
            virtualisation.oci-containers.containers.tools = mkRootlessContainer { image = pin "tools"; };
          }
        )
      ]
    );
  in
  failures c == [ ]
  && on c "tools" == [ "own-tools" ]
  && !lib.elem "link" (on c "caller")
  && (joins c).own-tools ? caller
  && !((joins c).own-caller ? tools);
pkgs.runCommand "own-networks" { } "touch $out"
