# The plan (nix/lib/plan): what a runner does not support is refused by path,
# and a built host follows its plan alone. The document is the one the
# resolver writes for the catalog and the Rust reader takes (agent/plan).
{ pkgs, host }:
let
  inherit (pkgs) lib;
  check = import ../lib/plan/check.nix { inherit lib; };
  nixos = import ../lib/plan/nixos.nix { inherit lib; };
  document = lib.importJSON ./plan.json;
  # The cases the other computers' reader takes too (agent/plan/src/places.rs).
  places = lib.importJSON ./places.json;
  placeOf = import ../lib/plan/places.nix { inherit lib; } { inherit (places) root places; };
  fails = value: !(builtins.tryEval (builtins.deepSeq value true)).success;
  id = "metube";
  app = document.apps.metube;
  with' = change: lib.recursiveUpdate document { apps.metube = change; };
  # What no manifest word asks for yet, rendered.
  rendered = render false { swapMb = 640; };
  render =
    compresses: limits:
    nixos.render
      {
        memory = import ../lib/plan/memory.nix {
          zramSwap.enable = compresses;
          swapDevices = [ ];
        };
        mkRootlessContainer = x: x;
        mkDotenvSecret = file: { inherit file; };
        inherit pkgs;
        mkSecretRender = x: x;
        database = "/state/db.env";
        mailPassword = "/run/secrets/mail";
        attached = _: [ ];
        secretPath = name: "/run/secrets/${name}";
        machineState = "/state";
        clientLogo = _: null;
        placeOf = _: name: _: { path = "/srv/${name}"; };
        peer = _: to: {
          host = to.run;
          inherit (to) port;
        };
        proxy = bridge: "the network of ${bridge}";
        vault = "/vault";
        logo = /no/such/icon;
        asset = name: /no/such/${name};
        subnet = _: wanted: wanted;
        front = { };
      }
      "metube"
      (
        lib.recursiveUpdate app {
          assistants = {
            name = "Films";
            about = "What to watch.";
            run = id;
            port = 9000;
            path = "/mcp";
            to = "gateway";
          };
          secrets.env = {
            source = "entered";
            variable = "KEY";
          };
          runs.metube = {
            environment = {
              AT = [
                "a "
                {
                  peer = {
                    run = "radarr";
                    port = 7878;
                    gives = "url";
                  };
                }
                "/x"
              ];
              FROM = [ { home = "proxy"; } ];
              KEYED = [
                "x"
                { secret = "env"; }
              ];
            };
            secrets = [ "env" ];
            limits = {
              memoryMb = 512;
              cpus = 2;
              pids = 256;
            }
            // limits;
          };
        }
      );
  optionsOf =
    compresses: limits:
    (render compresses limits).virtualisation.oci-containers.containers.${id}.extraOptions;
  ownOf =
    disks:
    (host.extendModules {
      modules = [
        {
          fleet.apps.own.resources.memoryMb = 512;
          zramSwap.enable = true;
          swapDevices = lib.mkForce disks;
        }
      ];
    }).config.virtualisation.oci-containers.containers.app-own.extraOptions;
  container = rendered.virtualisation.oci-containers.containers.${id};
  # A runner that cannot tell an app who passed the gate: it refuses the ones
  # that have to be told, and takes the others.
  plain = {
    name = "plain";
    supports = nixos.supports // {
      signIn = lib.remove "as" nixos.supports.signIn;
    };
  };
  # A real host, with one more module.
  # The app all of this is tried on.
  # On a host it is one from its folder, which no app of ours has to be there for.
  with-shelf = import ./with-shelf.nix { inherit lib host; };
  inherit (with-shelf) config;
  subject = "shelf";
  changed = module: (with-shelf.extendModules { modules = [ module ]; }).config;
  image = c: c.virtualisation.oci-containers.containers.${subject}.image;
  # A folder of it: another app's, a person's, on a disk of its own.
  lent = changed {
    fleet.places.shelf.rows = {
      owner = "tv";
      at = "/tank/films/videos";
    };
  };
  persons = changed {
    fleet.places.shelf.rows = {
      owner = "person:alice";
      at = "/mnt/films";
      disk = "0b1c-22";
    };
  };
  whoOf = c: c.fleet.plans.${c.networking.hostName}.apps.${subject}.route.who or "devices";
  rows = import ../lib/plan/rows.nix { inherit lib; } config;
  volumes = c: c.virtualisation.oci-containers.containers.${subject}.volumes;
  start = c: c.systemd.services.podman-shelf;
  stops = module: fails (changed module).system.build.toplevel.drvPath;
  # The same home with a table of what lives where.
  told =
    table:
    changed {
      fleet.site.source = lib.mkForce (
        pkgs.runCommand "site" { table = builtins.toJSON table; } ''
          cp -r ${host.config.fleet.site.source} $out
          chmod u+w $out
          printf %s "$table" >$out/homes.json
        ''
      );
    };
  lives =
    rows:
    told {
      version = 1;
      inherit rows;
    };
  numberOf = c: c.fleet.plans.${c.networking.hostName}.homes."app/shelf#shelf";
  away = {
    computer = "1f0c1f0c1f0c1f0c";
    number = 2;
  };
  tables = lib.importJSON ./homes-tables.json;
  # Why such a home is not built.
  refusedOf = rows: map (a: a.message) (lib.filter (a: !a.assertion) (lives rows).assertions);
  other = "example.org/other:1@sha256:${lib.concatStrings (lib.replicate 64 "0")}";
in
assert check nixos document == document;
assert fails (check nixos (document // { version = 1; }));
assert fails (check nixos (document // { version = 3; }));
assert fails (check nixos (document // { extra = true; }));
assert lib.all (c: fails (check nixos (with' c))) [
  { devices = [ ]; }
  { runs.metube.devices = [ "/dev/dri" ]; }
  { runs.metube.limits.gpus = 1; }
  { addresses.web.udp = true; }
  { addresses.web.metrics.token = "x"; }
  { folders.downloads.quota = 1; }
  { native.unknown = "x"; }
  # A value: a text, or pieces it knows, each one thing.
  { runs.metube.environment.A = [ { person = "x"; } ]; }
  {
    runs.metube.environment.A = [
      {
        secret = "x";
        home = "proxy";
      }
    ];
  }
  { runs.metube.environment.A = [ { peer.path = "/x"; } ]; }
  { files.x.text = [ [ "x" ] ]; }
];
assert fails (check plain document);
assert check plain (document // { apps = { inherit (document.apps) metube; }; }) != null;
assert
  container.environmentFiles.content == [
    "/run/secrets/metube-env"
    "/run/metube/values/env"
  ];
# Each piece is what it is here; one with a secret in it is not in the store.
assert
  removeAttrs container.environment (lib.attrNames app.runs.${id}.environment) == {
    AT = "a http://radarr:7878/x";
    FROM = "the network of traefik";
  };
# A sealed file that a value is made of starts the app again when it changes.
assert rendered.sops.secrets.metube-env.restartUnits == [ "podman-metube.service" ];
assert rendered.sops.secrets.metube-env.file == "/vault/metube/env.sops";
assert
  container.extraOptions == [
    "--memory=512m"
    "--memory-swap=640m"
    "--cpus=2"
    "--pids-limit=256"
    "--shm-size=1g"
    "--stop-timeout=30"
  ];
# Swap only where it is compressed memory, and the app's own word wins.
assert lib.elem "--memory-swap=512m" (optionsOf false { });
assert lib.elem "--memory-swap=768m" (optionsOf true { });
assert lib.elem "--memory-swap=640m" (optionsOf true { swapMb = 640; });
# The home's own apps go by the same rule.
assert lib.elem "--memory-swap=512m" (ownOf [ { device = "/dev/sda2"; } ]);
assert lib.elem "--memory-swap=768m" (ownOf [ ]);
# When memory is full, what starts the apps again is the last to end.
assert host.config.systemd.services.daedalus-controller.serviceConfig.OOMScoreAdjust == -900;
# What it offers to assistants is reached by the one that hands it on alone.
assert
  rendered.fleet.services.connectors == {
    Films = {
      url = "http://${id}:9000/mcp";
      description = "What to watch.";
    };
  };
assert rendered.fleet.privateBridges == { "tools-${id}" = id; };
assert rendered.fleet.networkRuns.gateway.attachments == [ "tools-${id}" ];
assert lib.elem "tools-${id}" rendered.fleet.networkRuns.${id}.attachments.content;
# NixOS builds what the plan says, and stops where there is none or where the
# app would answer at another address than the plan's.
assert !stops { };
assert
  image (changed {
    fleet.images.shelf = lib.mkForce other;
  }) == other;
assert stops {
  fleet.planned.shelf = lib.mkForce {
    settings.colour = "red";
    entered = [ ];
  };
};
# An app of one part has no network of its parts.
assert !(config.systemd.services ? podman-network-parts-shelf-net);
# A folder is where it was recorded or in the Daedalus folder.
assert lib.all (
  c:
  let
    found = builtins.tryEval (
      builtins.deepSeq (placeOf c.app c.name c.folder) (placeOf c.app c.name c.folder)
    );
  in
  if c ? path then
    found.value == {
      inherit (c) path;
      disk = c.disk or null;
    }
  else
    !found.success
) places.cases;
assert lib.head (volumes config) == "${config.fleet.stateRoot}/apps/shelf/rows:/data";
assert config.fleet.statePaths ? "${config.fleet.stateRoot}/apps/shelf/rows";
assert lib.head (volumes lent) == "/tank/films/videos:/data";
assert !(lent.fleet.statePaths ? "/tank/films/videos");
# A person's folder is mounted, never made; its disk is looked for first, for
# as long as it takes, and nothing else waits for it.
assert lib.head (volumes persons) == "/mnt/films:/data";
assert !(persons.fleet.statePaths ? "/mnt/films");
assert lib.hasInfix "shelf-disks-are-here" (start persons).preStart;
assert (start persons).unitConfig.WantsMountsFor == [ "/mnt/films" ];
assert !(lib.elem "/mnt/films" (lib.toList ((start persons).unitConfig.RequiresMountsFor or [ ])));
assert (start persons).unitConfig.StartLimitIntervalSec == 0;
assert !((start lent).unitConfig ? WantsMountsFor);
assert stops { fleet.places.shelf.films.at = "/tank/films"; };
assert stops { fleet.places.shelf.rows.owner = "person:alice"; };
# Required or not: without mail Ryot runs and says so, without its database it
# is not built.
assert
  let
    c = changed { fleet.mail.smtpHost = lib.mkForce ""; };
    ryot = c.virtualisation.oci-containers.containers.ryot.environment;
  in
  lib.elem "Ryot runs without mail. It cannot send reminders by mail." c.warnings
  && !(ryot ? SERVER_SMTP_SERVER)
  && ryot ? FRONTEND_URL
  && !(c.systemd.services ? ryot-smtp-env)
  && !lib.any (lib.hasInfix "runs without mail") config.warnings;
assert stops { fleet.modules.app-db.enable = lib.mkForce false; };
assert stops { fleet.webApps.shelf.hostname = lib.mkForce "elsewhere.example.org"; };
# Who can open an app is what the site chose, and starts as its own devices.
# Two apps at one name are no plan.
assert whoOf config == "devices";
assert
  whoOf (changed {
    fleet.networkLedger = lib.mkForce (
      builtins.toFile "network.json" (
        builtins.toJSON (
          lib.recursiveUpdate (lib.importJSON config.fleet.networkLedger) {
            overrides.http.${subject}.reach = "public";
          }
        )
      )
    );
  }) == "invited";
assert fails (
  rows.addresses (
    map rows.toAddress [
      {
        name = "films.example.org";
        app = "metube";
      }
      {
        name = "films.example.org";
        app = "ryot";
      }
    ]
  )
);
# What lives where is the home's table, site/homes.json: an app has the number
# of its row, and one that lives on another computer is not built here, planned
# or with Nix of its own. Without the file nothing moved.
assert numberOf config == 1;
# The controller reads the same tables (agent/src/controller/homes.rs), and
# neither builds or writes anything with one that is wrong, whatever app of it
# is asked for.
assert lib.all (
  t:
  let
    row = lib.splitString " " t.row;
    number = numberOf (told t.table);
  in
  if lib.head row == "first" then toString number == lib.last row else fails number
) tables.read;
assert lib.all (t: fails (numberOf (told t))) tables.refused;
# The words lead somewhere: a row changes when Daedalus turns the app on.
assert lib.any
  (
    m:
    lib.hasPrefix "immich lives on another computer" m
    && lib.hasInfix "delete it there and turn it on in Daedalus; else switch it off here" m
  )
  (refusedOf {
    "app/immich#server" = away;
  });
assert
  refusedOf {
    "app/nobody#web" = away;
    "app/immichframe#web" = away;
  } == [ ];
# What puts an app on another computer: its files, its settings and where its
# data is here. One that is not data alone has no settings, and says why.
assert
  let
    inherit (config.fleet.export.domains.placing.data) apps computer images;
  in
  computer == config.networking.hostName
  && images ? memos-database
  && apps.memos.enabled
  && lib.length apps.memos.folders == 2
  && apps.memos.settings.authGroups == [ "admins" ]
  && apps.memos.manifest.secrets.database.source == "generated"
  && !(apps.immich ? settings);
pkgs.writeText "plan" "ok"
