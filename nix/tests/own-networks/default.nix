# Every app on a network of its own (platform/own-networks/), on a whole host:
# who is on which, who has a way out, and that an app that comes changes no
# unit of the door, the ways in or the database. The scripts behind it run on a
# real podman in scripts.sh and in the proof `own-networks`.
{ pkgs, host }:
let
  # Off unless a home says so.
  base = host.extendModules { modules = [ { fleet.ownNetworks = true; } ]; };
  inherit (pkgs) lib;
  foldersIn = import ../../lib/manifest/folders-in.nix { inherit lib; };
  folderModule = app: import ../../lib/manifest/folder.nix app lib;
  bridgeOf = s: lib.head (lib.splitString ":" s);
  pin = name: "example.org/${name}:1@sha256:${lib.concatStrings (lib.replicate 64 "0")}";
  with' = modules: (base.extendModules { inherit modules; }).config;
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
  before = base.config;
  after = with' quiet;
  off = with' (quiet ++ [ { fleet.ownNetworks = lib.mkForce false; } ]);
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
  lists = changed (with' [ { fleet.ownNetworks = lib.mkForce false; } ]) off;
  door = before.fleet.offers.door.run;
  database = before.fleet.offers.database.run;
  # Where the apps found it before.
  databases = lib.findFirst (b: lib.elem database before.fleet.sharedBridges.${b}) null (
    lib.attrNames before.fleet.sharedBridges
  );
  # Who is on a network: its app, and who comes.
  onIt =
    c: network:
    lib.attrNames (
      lib.filterAttrs (_: all: lib.elem network (map bridgeOf all)) c.fleet.ownNetworkPlan.attachments
    )
    ++ lib.attrNames ((joins c).${network} or { });
  # Some containers more, each with what is said of its network.
  running = runs: [
    (
      { mkRootlessContainer, ... }:
      {
        fleet.networkRuns = runs;
        virtualisation.oci-containers.containers = lib.mapAttrs (
          name: _: mkRootlessContainer { image = pin name; }
        ) runs;
      }
    )
  ];
in
assert !host.config.fleet.ownNetworks;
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
  lib.hasInfix " --opt=isolate=true " made
  # The door that comes to it keeps its own way out.
  && lib.hasInfix " --opt=metric=200 " made
  && !lib.hasInfix " --internal " made;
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
# And only once the door refuses it, which no open app waits for.
assert
  let
    asks =
      c: id:
      lib.filter (lib.hasInfix "own-networks refused") (
        lib.toList c.systemd.services."podman-${id}".serviceConfig.ExecStartPre
      );
  in
  map (lib.hasSuffix " refused own-quiet-net") (asks after "quiet") == [ true ]
  && asks (with' (caller [ ])) "caller" == [ ];
# The door gives it the sign-in and nothing else of the home.
assert lib.hasInfix after.fleet.bridgeSubnets.own-quiet after.fleet.fromClosed;
assert lib.hasInfix "ClientIP(`fe80::/10`)" after.fleet.fromClosed;
assert before.fleet.fromClosed == null;
# It asks at the numbers and the database's port too.
assert lib.all (rule: lib.hasInfix after.fleet.fromClosed after.fleet.traefikRawRules.${rule}) [
  "zz-own-networks.yml"
  "postgres-tcp.yml"
];
# That one is copied last, and the answer to who asks for it stands for all.
assert
  lib.last (
    lib.sort (a: b: a < b) (
      lib.attrNames after.fleet.traefikRawRules
      ++ map (n: "${n}.yml") (lib.attrNames after.fleet.traefikRoutes)
    )
  ) == "zz-own-networks.yml";
# A network an app has with this off too is not one that goes when it is turned
# off: only what was made for this has the label that is asked for.
assert
  let
    c = with' (
      running {
        beside.attachments = [
          "iso-beside"
          door
        ];
      }
      ++ [
        {
          fleet.privateBridges.iso-beside = "beside";
          fleet.networkRuns.beside.app = "beside";
        }
      ]
    );
    labelled = network: lib.hasInfix " --label=daedalus.own=1 " (makes c network);
  in
  lib.elem "iso-beside" (on c "beside") && !labelled "iso-beside" && labelled "own-beside";
# The door starts with nothing of an app's in its command, and what comes before
# and after may fail.
assert
  let
    unit = after.systemd.services."podman-${door}";
    ours = lib.filter (lib.hasInfix "own-networks") (
      lib.toList unit.serviceConfig.ExecStartPre ++ lib.toList unit.serviceConfig.ExecStartPost
    );
  in
  lib.length ours == 2
  && lib.all (lib.hasPrefix "-") ours
  && unit.path == off.systemd.services."podman-${door}".path;
# An app with a part that has the internet and one that has not: whoever comes
# for the first alone does not meet the second.
assert
  let
    c = with' (running {
      shop = {
        app = "shop";
        attachments = [ "${door}:alias=shop-page" ];
      };
      shop-tools = {
        app = "shop";
        internet = false;
        attachments = [ databases ];
      };
    });
  in
  failures c == [ ]
  &&
    onIt c "own-shop" == [
      "shop"
      "shop-tools"
      database
    ]
  &&
    onIt c "out-shop" == [
      "shop"
      door
    ]
  && on c "shop-tools" == [ "own-shop" ]
  && lib.elem "out-shop:alias=shop-page" c.fleet.ownNetworkPlan.attachments.shop
  && c.fleet.proxyRange.shop == c.fleet.bridgeSubnets.out-shop
  && lib.hasInfix "join out-shop-net ${door} - -\n" c.environment.etc."daedalus/own-networks".text
  && c.fleet.fromClosed == null;
# The page is the closed part's: the door comes to it, and holds it.
assert
  let
    c = with' (running {
      shop = {
        app = "shop";
        attachments = [ door ];
      };
      shop-page = {
        app = "shop";
        internet = false;
        attachments = [ door ];
      };
    });
  in
  (joins c).own-shop ? ${door}
  && !((joins c).out-shop or { } ? ${door})
  && lib.hasInfix c.fleet.bridgeSubnets.own-shop c.fleet.fromClosed;
# No two pairs of apps come to one network, whatever their names.
assert
  let
    c = with' (running {
      a = {
        attachments = [ door ];
        asks = [ "b-c" ];
      };
      a-b = {
        attachments = [ door ];
        asks = [ "c" ];
      };
      b-c.attachments = [ door ];
      c.attachments = [ door ];
    });
  in
  failures c == [ ]
  &&
    onIt c "link-a.b-c" == [
      "a"
      "b-c"
    ]
  &&
    onIt c "link-a-b.c" == [
      "a-b"
      "c"
    ];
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
  && both "caller" "quiet" == [ "link-caller.quiet" ]
  && both "caller" "other" == [ "link-caller.other" ]
  && both "quiet" "other" == [ ]
  && lib.hasInfix " --internal " (makes c "link-caller.quiet")
  && lib.hasInfix "net link-caller.quiet-net ${
    c.fleet.bridgeSubnets."link-caller.quiet"
  }\n" c.environment.etc."daedalus/own-networks".text;
# Two that come to one range: what to write is said as Nix reads it.
assert
  let
    said = failures (
      with' (
        quiet
        ++ caller [ "quiet" ]
        ++ [
          { fleet.bridgeSubnets = lib.genAttrs [ "own-quiet" "link-caller.quiet" ] (_: "10.150.1.0/24"); }
        ]
      )
    );
  in
  lib.assertMsg (lib.any (lib.hasInfix "fleet.bridgeSubnets.\"link-caller.quiet\".") said) (
    toString said
  );
# And a network of that name that somebody else is on is not the app's.
assert lib.any (lib.hasInfix "own-quiet is already taken by another network") (
  failures (with' (quiet ++ running { beside.attachments = [ "own-quiet" ]; }))
);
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
