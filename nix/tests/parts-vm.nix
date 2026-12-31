# An app of three parts (./parts/modules/board) really run, both ways a
# computer runs apps, each in a VM of its own:
#
#   nixos  the host's own units, word for word as the test host has them;
#   agent  the agent's rootless podman (agent/src/node/containers/), on a plan
#          given to it by root.
#
# The same is asked of both: the parts start in order and once each is ready;
# they reach each other by name and no other app reaches them; each one killed
# comes back alone; the power cut while they start leaves a whole app; an
# update whose part never answers goes back whole with the data kept; and the
# app removed leaves nothing but its data.
#
# Not flake checks (no VM builds in CI). Run them by hand, side by side:
# `nix build --no-link .#vmtest-parts-nixos .#vmtest-parts-agent -L`.
{
  pkgs,
  host,
  discover,
  agent,
}:
let
  inherit (pkgs) lib;
  images = import ./parts-vm-image.nix { inherit pkgs; };
  found = discover [ ./parts/modules ];
  board = found.catalog.board.manifest;
  silent.runs.database.arguments = [ "silent" ];

  # ── NixOS ────────────────────────────────────────────────────────────────
  hostWith =
    front: changes:
    (host.extendModules {
      modules = found.imports ++ [
        {
          fleet = {
            moduleDefinitions.board = lib.recursiveUpdate board changes;
            modules.board.enable = true;
            ownNetworks = true;
            front.apps = front;
            images = {
              board = images.plain.reference;
              board-quick = images.plain.reference;
              board-rows = images.own.reference;
            };
          };
        }
      ];
    }).config;
  good = hostWith { } { };
  moved = hostWith { board = 18100; } { };
  unitsOf =
    c: names:
    lib.genAttrs (map (n: "${n}.service") names) (n: {
      inherit (c.systemd.units.${n}) text wantedBy;
    });
  parts = [
    "podman-board"
    "podman-board-cache"
    "podman-board-database"
    "board-cache-ready"
    "board-database-ready"
  ];
  # And the networks they are on.
  networks =
    c:
    map (s: "podman-network-${lib.head (lib.splitString ":" s)}-net") (
      lib.unique (
        lib.concatMap (id: c.fleet.ownNetworkPlan.attachments.${id}) [
          "board"
          "board-cache"
          "board-database"
        ]
      )
    );
  # What every app's containers need first.
  before = [
    "podman-rootless-ready"
    "podman-network-traefik-net"
  ];
  apps = good.fleet.appsUser;
  appsAccount = {
    inherit (apps) user group home;
    run = apps.runtimeDir;
  };
  places = map (v: lib.head (lib.splitString ":" v)) (
    lib.concatMap (n: good.virtualisation.oci-containers.containers.${n}.volumes) [
      "board-cache"
      "board-database"
    ]
  );

  # The person, the account whose containers they are, and their folders.
  hostUser = {
    users = import ./accounts.nix good;
    systemd.services.state-paths = {
      wantedBy = [ "multi-user.target" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${pkgs.coreutils}/bin/install -d -o ${apps.user} -g ${apps.group} ${lib.escapeShellArgs places}";
      };
    };
  };

  # ── NixOS, an app's folder put in and taken out ──────────────────────────
  home = host.config;
  withFolder =
    (import ./with-shelf.nix {
      inherit lib host;
      image = images.own.reference;
    }).config;
  # All that the folder brings: every unit and data folder the home has not.
  more = of: lib.subtractLists (lib.attrNames (of home)) (lib.attrNames (of withFolder));
  itsUnits = map (lib.removeSuffix ".service") (more (c: c.systemd.units));
  itsFolders = more (c: c.fleet.statePaths);

  # ── NixOS, the page opened through the agent's own front ──────────────────
  movedUnits = before ++ [ "daedalus-front-guard" ] ++ parts ++ networks moved;

  # ── the agent ────────────────────────────────────────────────────────────
  run =
    image: more:
    {
      image = image.reference;
      environment = { };
      mounts = [ ];
    }
    // more;
  app = argument: {
    name = "Board";
    icon = "x";
    folders.rows = {
      kind = "state";
      owner = "board";
      user = 70;
    };
    runs = {
      board = run images.plain {
        environment = {
          ROWS = "http://board-database:5432";
          QUICK = "http://board-cache:6379";
        };
        inherit (board.runs.board) arguments dependsOn;
      };
      cache = run images.plain {
        inherit (board.runs.cache) arguments ready stopSeconds;
      };
      database = run images.own {
        inherit (board.runs.database) ready stopSeconds;
        arguments = [ argument ];
        mounts = [
          {
            folder = "rows";
            target = "/data";
          }
        ];
      };
    };
    addresses.web = {
      run = "board";
      port = 8080;
      health = "/";
    };
    route = {
      address = "web";
      name = "board.localhost";
    };
  };
  other = {
    name = "Other";
    icon = "x";
    folders = { };
    runs.other = run images.plain { arguments = [ "silent" ]; };
    addresses = { };
  };
  plan =
    name: apps:
    pkgs.writeText "${name}.json" (
      builtins.toJSON {
        version = 4;
        machine = "desk";
        timezone = "Europe/Lisbon";
        homes = lib.concatMapAttrs (
          id: a: lib.mapAttrs' (run: _: lib.nameValuePair "app/${id}#${run}" 1) a.runs
        ) apps;
        inherit apps;
      }
    );

  # Python in files of its own, after its constants.
  script =
    file: constants:
    "import shlex\n"
    + lib.concatStrings (lib.mapAttrsToList (k: v: "${k} = ${builtins.toJSON v}\n") constants)
    + lib.optionalString (constants ? ACCOUNT) (builtins.readFile ./as-apps.py)
    + builtins.readFile ./parts-vm.py
    + builtins.readFile file;
in
{
  nixos = pkgs.testers.runNixOSTest {
    name = "parts-nixos";
    skipTypeCheck = true;
    skipLint = true;
    nodes.machine =
      { config, ... }:
      {
        imports = [
          images.machine
          hostUser
        ];
        options.running = lib.mkOption {
          type = lib.types.raw;
          default = good;
          description = "The host whose units these are; null when it has no such app.";
        };
        config = {
          systemd.units =
            unitsOf good before
            # What takes away what an app left, told of the apps of its host.
            // unitsOf (if config.running == null then host.config else config.running) [ "apps-gone" ]
            // lib.optionalAttrs (config.running != null) (
              unitsOf config.running (parts ++ networks config.running)
            );
          # The list the units read, whoever is on it.
          environment.etc = lib.optionalAttrs (config.running != null) {
            "daedalus/own-networks".text = config.running.environment.etc."daedalus/own-networks".text;
          };
          specialisation = {
            never.configuration.running = lib.mkForce (hostWith { } silent);
            gone.configuration.running = lib.mkForce null;
          };
        };
      };
    testScript = script ./parts-vm-nixos.py {
      USER = good.fleet.operator.user;
      ACCOUNT = appsAccount;
      IMAGE = images.plain.reference;
      ROWS = lib.findFirst (lib.hasSuffix "/rows") (throw "no rows") places;
    };
  };

  folder = pkgs.testers.runNixOSTest {
    name = "folder";
    skipTypeCheck = true;
    skipLint = true;
    nodes.machine = {
      imports = [
        images.machine
        hostUser
      ];
      systemd = {
        units = unitsOf home (before ++ [ "apps-gone" ]);
        # Where a home keeps the secrets it makes.
        tmpfiles.rules = [ "d ${home.fleet.machineState} 0700 ${apps.user} ${apps.group} -" ];
      };
      specialisation.shelf.configuration.systemd = {
        units =
          unitsOf withFolder itsUnits // lib.mapAttrs (_: lib.mkForce) (unitsOf withFolder [ "apps-gone" ]);
        services.its-folders = {
          wantedBy = [ "multi-user.target" ];
          before = map (unit: "${unit}.service") itsUnits;
          serviceConfig.Type = "oneshot";
          script = "install -d -o ${apps.user} -g ${apps.group} ${lib.escapeShellArgs itsFolders}";
        };
      };
    };
    testScript = script ./folder-vm.py {
      ACCOUNT = appsAccount;
      IMAGE = images.plain.reference;
      NET = lib.removePrefix "podman-network-" (lib.last before);
      LIST = "${./remove-vm/list.sh}";
      ROWS = lib.findFirst (lib.hasSuffix "/rows") (throw "no rows") itsFolders;
    };
  };

  front = pkgs.testers.runNixOSTest {
    name = "front";
    skipTypeCheck = true;
    skipLint = true;
    nodes.machine = {
      imports = [
        images.machine
        hostUser
      ];
      systemd.units = unitsOf moved movedUnits;
      environment.systemPackages = [ pkgs.curl ];
    };
    testScript = script ./front-vm.py {
      USER = good.fleet.operator.user;
      ACCOUNT = appsAccount;
      IMAGE = images.plain.reference;
    };
  };

  agent = pkgs.testers.runNixOSTest {
    name = "parts-agent";
    skipTypeCheck = true;
    skipLint = true;
    nodes.machine = {
      imports = [ images.machine ];
      environment.systemPackages = [
        agent
        pkgs.curl
      ];
      # The agent finds its tools where a plain Linux has them, and so does
      # what it starts for the apps' user.
      systemd.tmpfiles.rules =
        map (t: "L+ /usr/bin/${t} - - - - /run/current-system/sw/bin/${t}") [
          "bash"
          "chown"
          "mkdir"
          "nsenter"
          "setpriv"
          "test"
          "timeout"
        ]
        # The file its installer writes; empty is every default.
        ++ [
          "d /var/lib/daedalus-agent 0755 root root -"
          "f /var/lib/daedalus-agent/config.toml 0600 root root -"
        ];
      systemd.services.agent = {
        wantedBy = [ "multi-user.target" ];
        path = [
          "/run/wrappers"
          "/run/current-system/sw"
        ];
        serviceConfig = {
          ExecStart = "${lib.getExe' agent "daedalus-agent"} run";
          Restart = "always";
          ProtectHome = "read-only";
          PrivateTmp = true;
        };
      };
    };
    testScript = script ./parts-vm-agent.py {
      HOME = "/var/lib/uru-apps/home";
      ROWS = "/var/lib/uru-apps/apps/board/rows";
      BOTH = plan "both" {
        inherit other;
        board = app "rows";
      };
      NEVER = plan "never" {
        inherit other;
        board = app "silent";
      };
      ALONE = plan "alone" { inherit other; };
    };
  };
}
