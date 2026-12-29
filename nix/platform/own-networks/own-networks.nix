# platform/own-networks: every app has a network of its own, so
# `internet: false` is held and no app reaches another by its name or address.
#
# **On which networks.** `own-<app>` has no way out: the app's parts are on
# it, and what was asked of them on a network many share comes to it (the
# door, the database, whoever reads their numbers, whom they ask). A part that
# says it needs the internet is on `out-<app>` as well, where nobody else is.
# lib/own-networks.nix works it out from what each module attaches to.
# The home's own containers (`fleet.homeRuns`) stay on the networks they share.
#
# **The door joins without a restart.** Its unit names no app. The unit that
# makes an app's network puts the door on it while the door runs (`podman
# network connect`: what is open stays open), before the app starts. A door
# that starts is made with every network that is there (podman-on-networks.sh)
# and asks once more when it runs, for one that was made meanwhile. The ways in
# (tunnel, VPN, sign-in) are on the door's first network, in its unit as before,
# so none of this can close one: a join that fails is said and tried again at
# the app's next start, never a door that does not start.
#
# **An app that goes** leaves its network behind with the door on it, empty.
# Taking the door off would cut every connection it has, so it goes at the
# door's next start. One that is gone by then is not in the list, and one that
# is in the list and not there is passed over.
#
# **`fleet.ownNetworks = false`** is the shared networks as they were, unit for
# unit, and says that nothing is held back. Turning it on restarts the door and
# the database once, with every app: it is for a day with somebody at home.
{
  config,
  lib,
  pkgs,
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
  shut = lib.filterAttrs (_: a: a.closed) plan.apps;
  door = cfg.offers.ingress.run or "traefik";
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
    map (n: "net ${n}-net ${if own ? ${n} then cfg.bridgeSubnets.${n} else "-"}\n") (
      lib.attrNames own ++ plan.open ++ lib.attrNames cfg.privateBridges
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
      pkgs.gawk
      pkgs.gnugrep
      pkgs.util-linux
    ];
    text = ''
      LIST=/etc/${listAt}
      PODMAN=${podman}
      SHUT=${lib.getExe shutHere}
      LOCK=${lib.escapeShellArg "${cfg.appsUser.runtimeDir}/own-networks.lock"}
      ${builtins.readFile ./own-networks.sh}
    '';
  };
  asks = lib.getExe networks;
  onNetworks =
    who:
    pkgs.writeShellApplication {
      name = "podman";
      text = ''
        WHO=${lib.escapeShellArg who}
        NETWORKS=${asks}
        PODMAN=${podman}
        ${builtins.readFile ./podman-on-networks.sh}
      '';
    };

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
      default = true;
      description = ''
        Whether each app has a network of its own. Off, the apps share one with
        the door and one with the database as they did before, and nothing holds
        back an app that says it needs no internet. Turning it on restarts the
        door, the database and every app once: do it with somebody at home.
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
        app-db = [ "pg" ];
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
            # Those with no way out.
            closed = cfg.internalBridges ++ lib.attrNames own;
            flags =
              lib.genAttrs (lib.attrNames own ++ lib.attrNames cfg.privateBridges) (_: [
                "--label=daedalus.own=1"
              ])
              // lib.genAttrs plan.open (_: [
                "--label=daedalus.own=1"
                "--opt=isolate=true"
              ]);
          }
        else
          {
            attachments = declared;
            joins = { };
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
        if on && plan.joins ? ${"own-${r.app}"}.${door} then
          cfg.bridgeSubnets."own-${r.app}"
        else
          cfg.bridgeSubnets.traefik
      ) runs;
    };
    fromClosed = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      readOnly = true;
      description = ''
        For a rule of the door: the visit is from an app that says it needs no
        internet. Null where there is none.
      '';
      # What comes in by a port of this computer has the door's own address or
      # the network's first one, on whichever network podman takes.
      default =
        if !on || shut == { } then
          null
        else
          lib.concatMapStringsSep " || " (
            a:
            let
              subnet = cfg.bridgeSubnets.${a.network};
            in
            "(ClientIP(`${subnet}`) && !ClientIP(`${at subnet 254}`) && !ClientIP(`${at subnet 1}`))"
          ) (lib.attrValues shut);
    };
  };

  config = lib.mkMerge [
    (lib.mkIf (!on) {
      warnings = lib.optional (silent != [ ]) ''
        ${lib.concatStringsSep ", " silent}: says it needs no internet, and nothing holds it back while fleet.ownNetworks is off.
      '';
    })
    (lib.mkIf on {
      fleet.bridgeSubnets = lib.mapAttrs (
        n: _: lib.mkDefault (cfg.allocations.subnet n (usual.of n))
      ) own;

      # A closed app is on the door's network and could ask the door for any
      # page of the home. It gets the sign-in and no other.
      fleet.traefikRawRules."own-networks.yml" = lib.mkIf (cfg.fromClosed != null) (
        let
          router = {
            rule = "(${cfg.fromClosed})${lib.optionalString (signIn != "") " && !Host(`${signIn}`)"}";
            priority = 1000000;
            service = "noop@internal";
            middlewares = [ "own-networks-nobody" ];
          };
        in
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
            path = lib.mkIf (lib.elem id cfg.homeRuns) (lib.mkBefore [ (onNetworks id) ]);
            # `-`: whoever comes to the apps starts whatever became of theirs.
            serviceConfig.ExecStartPost = [ "-${asks} joins ${id}" ];
          };
        }) comers
        # Before, so it never runs unguarded; after, for the first container
        # of all, which makes the namespace the rules are in.
        ++ lib.concatMap (
          a:
          map (id: {
            "podman-${id}".serviceConfig = {
              ExecStartPre = [ "${asks} shut" ];
              ExecStartPost = [ "${asks} shut" ];
            };
          }) a.runs
        ) (lib.attrValues plan.apps)
      );

      assertions =
        lib.mapAttrsToList (
          app: a: usual.says config a.network "of ${app}" (usual.met config a.network)
        ) plan.apps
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
