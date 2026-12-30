# platform/own-networks: every app has a network of its own, so
# `internet: false` is held and no app reaches another by its name or address.
#
# **On which networks.** `own-<app>` has no way out: the app's parts are on
# it, and what was asked of them on a network many share comes to it (the
# door, the database, whoever reads their numbers). A part that has the
# internet is on `out-<app>` as well, where no other app is. Beside a part that
# has none, who comes only for the open parts comes there, and the closed one
# never meets them.
# Two apps meet only if one says that it asks the other, on `link-<a>.<b>`.
# lib/own-networks.nix works it out from what each module attaches to.
# The home's own containers (`fleet.homeRuns`) stay on the networks they share.
#
# **The door joins without a restart.** Its unit names no app. The unit that
# makes an app's network puts the door on it while the door runs (`podman
# network connect`: what is open stays open), before the app starts. A door
# that starts is made as its unit says and nothing more, and joins every
# network that is there once it runs. So no app's network can keep it from
# starting: the ways in (tunnel, VPN, sign-in) are on its first network, there
# from the first moment. A join that fails is said, and tried again when the
# door, or the unit of that network, is started again. The door starts all the
# same. The network's unit fails, so a landing undoes itself; the app starts.
#
# **A closed app starts once the door refuses it.** The rule that does names its
# range, so it is new when the app is, and the door reads it a moment after. An
# app that the door would still serve is not started, and tries again.
#
# **An app that goes** leaves its network behind with the door on it, empty.
# Taking the door off would cut every connection it has, so it goes before the
# door's next start.
#
# **`fleet.ownNetworks = false`** is the shared networks as they were, unit for
# unit, and says that nothing is held back. Turning it on restarts the door and
# the database once, with every app: it is for a day with somebody at home.
# Turned off again, the networks it made go at the computer's next start.
{
  config,
  lib,
  pkgs,
  mkRootlessOneshot,
  ...
}:
let
  cfg = config.fleet;
  inherit (import ../lib/fleet-lib.nix { inherit lib; }) bridgeOf;
  usual = import ../lib/usual-subnet.nix { inherit lib; };
  inherit (config.virtualisation.oci-containers) containers;
  podman = "${pkgs.podman}/bin/podman";

  records = (import ../lib/network-runs.nix { inherit lib; }).resolve cfg.networkRuns;
  declared = lib.mapAttrs (_: r: r.attachments) records.records;
  runs = lib.mapAttrs (
    id: r:
    let
      c = containers.${id};
    in
    {
      inherit (r) internet;
      attachments = declared.${id};
      peers = r.asks ++ map (p: p.run) (lib.attrValues r.peers);
      app = if r.app == null then id else r.app;
      owner = if c.join == null then id else c.join;
      alone = c.join == null && c.networkVariant == "ordinary";
    }
  ) cfg.networkRuns;

  plan = import ../lib/own-networks.nix { inherit lib; } {
    inherit runs;
    private = cfg.privateBridges;
    shared = cfg.sharedBridges;
    home = cfg.homeRuns;
    closed = cfg.internalBridges;
  };

  on = cfg.ownNetworks;
  own = lib.mapAttrs' (_: a: lib.nameValuePair a.network a) plan.apps;
  # Nobody but whom it is made for gets into one of these.
  mine = lib.attrNames own ++ plan.links;
  # The closed ones the door is on.
  shut = lib.filterAttrs (_: a: a.closed && comes a.network) plan.apps;
  door = cfg.offers.door.run or "";
  comes = network: plan.joins ? ${network}.${door};
  # The other networks it is on, whose range an app is told.
  told = lib.filter comes plan.open;
  # Where the home's own containers meet it.
  front = lib.findFirst (b: lib.elem door cfg.sharedBridges.${b}) door (
    lib.attrNames cfg.sharedBridges
  );
  # The last address is the door's: podman gives out the first ones.
  at =
    subnet: n: lib.concatStringsSep "." (lib.take 3 (lib.splitString "." subnet) ++ [ (toString n) ]);
  signIn = lib.head (lib.splitString "/" (lib.removePrefix "https://" cfg.sso.issuerUrl) ++ [ "" ]);

  words = xs: if xs == [ ] then "-" else lib.concatStringsSep "," xs;
  joinLine =
    network: host: aliases:
    let
      isDoor = host == door && own ? ${network};
      # A closed app finds the sign-in at the door, where it could not go.
      names =
        map (lib.removePrefix "alias=") aliases
        ++ lib.optional (isDoor && own.${network}.closed && signIn != "") signIn;
    in
    "join ${network}-net ${host} ${
      if isDoor then at cfg.bridgeSubnets.${network} 254 else "-"
    } ${words names}\n";
  list = lib.concatStrings (
    map (n: "net ${n}-net ${if lib.elem n mine then cfg.bridgeSubnets.${n} else "-"}\n") (
      mine ++ plan.open
    )
    ++ lib.concatLists (
      lib.mapAttrsToList (network: hosts: lib.mapAttrsToList (joinLine network) hosts) plan.joins
    )
  );
  # At one path, so a unit that reads it is the same whatever app comes or goes.
  listAt = "daedalus/own-networks";
  shutHere = pkgs.writeShellApplication {
    name = "own-networks-shut";
    runtimeInputs = [
      pkgs.gawk
      pkgs.gnugrep
      pkgs.coreutils
      pkgs.iproute2
    ];
    text = ''
      LIST=/etc/${listAt}
      ${builtins.readFile ./shut.sh}
    '';
  };
  networks = pkgs.writeShellApplication {
    name = "own-networks";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.gnugrep
      pkgs.util-linux
    ];
    text = ''
      LIST=/etc/${listAt}
      PODMAN=${podman}
      SHUT=${lib.getExe shutHere}
      LOCK=${lib.escapeShellArg "${cfg.appsUser.runtimeDir}/own-networks.lock"}
      CURL=${lib.getExe pkgs.curl}
      LIMIT=60
      ${builtins.readFile ./own-networks.sh}
    '';
  };
  asks = lib.getExe networks;

  # Whoever comes to the apps. The home's own are made ready before the first
  # app, so that one restarts nothing either.
  comers = lib.unique (
    lib.filter (id: lib.elem id cfg.homeRuns && runs ? ${id}) (
      lib.concatLists (lib.attrValues cfg.sharedBridges)
    )
    ++ lib.concatMap lib.attrNames (lib.attrValues plan.joins)
  );

  # Two that met on a shared network, and one names the other: `asks` is
  # missing, and the call would find nobody.
  names =
    id:
    let
      c = containers.${id};
      text = lib.concatStringsSep "\n" (lib.attrValues c.environment ++ c.cmd);
    in
    lib.filter (to: lib.hasInfix "//${to}:" text || lib.hasInfix "@${to}:" text);
  meets =
    a: b:
    let
      nets =
        id:
        map bridgeOf plan.attachments.${id}
        ++ lib.attrNames (lib.filterAttrs (_: hosts: hosts ? ${id}) plan.joins);
    in
    lib.intersectLists (nets a) (nets b) != [ ];
  lost = lib.concatMap (
    id:
    let
      before = map bridgeOf declared.${id};
      near = lib.filter (
        to: to != id && lib.intersectLists before (map bridgeOf declared.${to}) != [ ] && !meets id to
      ) (lib.attrNames runs);
    in
    map (to: "${id} calls ${to}") (names id near)
  ) (lib.filter (id: runs.${id}.alone && declared.${id} != [ ]) (lib.attrNames runs));

  silent = lib.attrNames (lib.filterAttrs (_: r: !r.internet) runs);
in
{
  options.fleet = {
    ownNetworks = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Whether each app has a network of its own. Off, the apps share one with
        the door and one with the database as they did before, and nothing holds
        back an app that says it needs no internet. Off for now: turning it on
        restarts the door, the database and every app once, so an update must
        not do it by itself. Do it with somebody at home.
      '';
    };
    homeRuns = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = ''
        The home's own containers: the door, the ways in, the sign-in, the
        database, what watches the rest. They stay on the networks they share.
        Every other container is an app, and gets a network of its own.
      '';
    };
    sharedBridges = lib.mkOption {
      type = lib.types.attrsOf (lib.types.listOf lib.types.str);
      default = { };
      example = {
        numbers = [ "collector" ];
      };
      description = ''
        The networks many apps attach to, and the containers they go there for.
        An app leaves such a network, and those containers come to its own.
      '';
    };
    privateBridges = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      default = { };
      internal = true;
      description = "The networks that were one app's before, and the app.";
    };
    ownNetworkPlan = lib.mkOption {
      type = lib.types.raw;
      readOnly = true;
      description = "What each container is really on, and who joins which network while it runs.";
      default =
        if on then
          {
            inherit (plan) attachments joins;
            # The ranges the door refuses.
            refused = map (a: cfg.bridgeSubnets.${a.network}) (lib.attrValues shut);
            # Those with no way out.
            closed = cfg.internalBridges ++ mine;
            flags =
              # Made for this alone, so it goes when this is off.
              lib.genAttrs mine (_: [ "--label=daedalus.own=1" ])
              // lib.genAttrs plan.open (_: [
                "--label=daedalus.own=1"
                "--opt=isolate=true"
                # Whoever comes keeps its own way out.
                "--opt=metric=200"
              ]);
          }
        else
          {
            attachments = declared;
            joins = { };
            refused = [ ];
            closed = cfg.internalBridges;
            flags = { };
          };
    };
    proxyRange = lib.mkOption {
      type = lib.types.lazyAttrsOf lib.types.str;
      readOnly = true;
      description = "Where the door calls each container from: the range an app is told to believe.";
      default = lib.mapAttrs (
        id: r:
        cfg.bridgeSubnets.${
          lib.findFirst (n: on && comes n) front [
            "own-${r.app}"
            "out-${r.app}"
          ]
        }
      ) runs;
    };
    fromClosed = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      readOnly = true;
      description = ''
        For a rule of the door: the visit is from an app that says it needs no
        internet. Null where there is none. The door's own module refuses it.
      '';
      default =
        if cfg.ownNetworkPlan.refused == [ ] then
          null
        else
          import ./from-closed.nix cfg.ownNetworkPlan.refused;
    };
  };

  config = lib.mkMerge [
    (lib.mkIf (!on) {
      warnings = lib.optional (silent != [ ]) ''
        ${lib.concatStringsSep ", " silent}: says it needs no internet, and nothing holds it back while fleet.ownNetworks is off.
      '';
      # What it made while it was on: there is no list, so all of them.
      systemd.services.own-networks-clean = mkRootlessOneshot {
        description = "Remove the networks apps had of their own";
        needsNetwork = false;
        execStart = "${asks} clean";
      };
    })
    (lib.mkIf on {
      fleet.bridgeSubnets = lib.genAttrs (mine ++ told) (
        n: lib.mkDefault (cfg.allocations.subnet n (usual.of n))
      );

      environment.etc.${listAt}.text = list;

      systemd.services = lib.mkMerge (
        lib.mapAttrsToList (network: hosts: {
          "podman-network-${network}-net" = {
            before = map (h: "podman-${h}.service") (lib.attrNames hosts);
            restartTriggers = [ (builtins.toJSON hosts) ];
            serviceConfig.ExecStartPost = [ "${asks} joined ${network}-net" ];
          };
        }) plan.joins
        ++ map (id: {
          "podman-${id}" = {
            # `-`: whoever comes to the apps starts whatever became of theirs.
            serviceConfig = {
              ExecStartPre = lib.mkAfter [ "-${asks} clean" ];
              ExecStartPost = [ "-${asks} joins ${id}" ];
            };
          };
        }) comers
        # Before, so it never runs unguarded; after, for the first container
        # of all, which makes the namespace the rules are in.
        ++ lib.concatLists (
          lib.mapAttrsToList (
            app: a:
            map (id: {
              "podman-${id}".serviceConfig = {
                ExecStartPre = [
                  "${asks} shut"
                ]
                ++ lib.optional (shut ? ${app}) "${asks} refused ${a.network}-net";
                ExecStartPost = [ "${asks} shut" ];
              };
            }) a.runs
          ) plan.apps
        )
      );

      assertions =
        map (n: usual.says config n "of the apps in its name" (usual.met config n)) (mine ++ told)
        ++ map (id: {
          assertion =
            runs.${id}.alone
            && lib.all (s: lib.elem (bridgeOf s) cfg.ownNetworkPlan.closed) plan.attachments.${id};
          message = "${id} says it needs no internet, and is on a network that has it (${
            toString plan.attachments.${id}
          }).";
        }) silent
        ++ [
          {
            assertion = lost == [ ];
            message = ''
              ${lib.concatStringsSep "; " lost}. They met on a network they shared, and each app has its own now.
              Say whom it calls: fleet.networkRuns.<caller>.asks = [ "<called>" ];
            '';
          }
        ];
    })
  ];
}
