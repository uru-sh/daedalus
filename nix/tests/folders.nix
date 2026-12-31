# An app is a folder: one nobody here has heard of is put among a home's own
# modules, and everything is there with nothing else changed. Beside it are
# folders that are wrong, each in its way, and an app that is on and has no
# folder any more. Each is one sentence, and none stops the rest: only one that
# is on stops the build, so that it keeps running as it was.
{
  pkgs,
  engine,
}:
let
  inherit (pkgs) lib;
  foldersIn = import ../lib/manifest/folders-in.nix { inherit lib; };
  folderModule = app: import ../lib/manifest/folder.nix app lib;
  wrong = foldersIn {
    root = ./folders-wrong;
    all = true;
  };
  ours = foldersIn { root = ./folders-ours; };
  home = extra: (hostOf extra).config;
  hostOf =
    extra:
    engine.lib.mkHost {
      hostName = "box";
      site = ../../example-host/site;
      modules = ./folders;
      custom = ../../example-host/custom;
      hardware = ../../example-host/hardware-configuration.nix;
      extraModules = [ ../../example-host/configuration.nix ] ++ extra;
    };
  notes = home [
    {
      fleet.modules.notes = {
        enable = true;
        settings = {
          language = "es";
          langauge = "es";
        };
      };
    }
  ];
  beside = home (
    [
      {
        fleet.folders.own = lib.mkAfter [ wrong.source ];
        fleet.modules.notes.enable = true;
      }
    ]
    ++ map folderModule wrong.apps
  );
  # The same, and one of them is on.
  broken = home (
    [
      {
        fleet.folders.own = lib.mkAfter [ wrong.source ];
        fleet.modules = {
          notes.enable = true;
          torn.enable = true;
        };
      }
    ]
    ++ map folderModule wrong.apps
  );
  # An app that asks whether one of its parts runs.
  asked = foldersIn { root = ./folders-asked; };
  # The same, and that part asks for a key.
  locked = foldersIn { root = built lockedFolder; };
  # What was built, as the path that a folder is given by.
  built =
    drv: builtins.seq (builtins.readDir drv) (/. + builtins.unsafeDiscardStringContext "${drv}");
  lockedFolder = pkgs.runCommand "folders-locked" { nativeBuildInputs = [ pkgs.jq ]; } ''
    cp -r ${./folders-asked} $out
    chmod -R u+w $out
    jq '.secrets.key = {ask: "A key."} | .runs.find.environment.KEY = "@secret.key@"' \
      ${./folders-asked/pictures/app.json} > $out/pictures/app.json
  '';
  pictures = settings: (picturesOf asked settings).config;
  picturesOf =
    folder: settings:
    hostOf (
      [
        {
          fleet.folders.own = lib.mkAfter [ folder.source ];
          fleet.modules.pictures = {
            enable = true;
            inherit settings;
          };
        }
      ]
      ++ map folderModule folder.apps
    );
  found = pictures { };
  plain = pictures { find = false; };
  refused = config: map (a: a.message) (lib.filter (a: !a.assertion) config.assertions);
  # `notes` in a group and beside it, `notes-db` beside a part of the same name,
  # and a name of Daedalus itself.
  meeting = engine.lib.mkHost {
    hostName = "box";
    site = ../../example-host/site;
    modules = ./folders-met;
    custom = ../../example-host/custom;
    hardware = ../../example-host/hardware-configuration.nix;
    extraModules = [
      ../../example-host/configuration.nix
      {
        fleet.modules.notes.enable = true;
        fleet.images = lib.genAttrs [ "notes" "notes-db" ] (
          _: "docker.io/example/notes:1@sha256:${lib.concatStrings (lib.replicate 64 "1")}"
        );
      }
    ];
  };
  met = meeting.config;
  # Daedalus brings `notes`, and the home has a folder of its own with that name.
  bothHave =
    written:
    (engine.lib.mkHost {
      hostName = "box";
      site = ../../example-host/site;
      modules = ./parts/modules;
      custom = ../../example-host/custom;
      hardware = ../../example-host/hardware-configuration.nix;
      extraModules = [
        ../../example-host/configuration.nix
        (folderModule (lib.head (foldersIn { root = ./folders; }).apps))
        {
          fleet.folders = {
            inherit written;
            ours = lib.mkForce (foldersIn { root = ./folders; }).source;
            own = lib.mkForce [ (foldersIn { root = ./folders-twice; }).source ];
          };
          fleet.modules.notes.enable = true;
          fleet.images.notes = "docker.io/example/notes:1@sha256:${lib.concatStrings (lib.replicate 64 "1")}";
        }
      ];
    }).config;
  isTheirs = bothHave { notes = "own"; };
  isOurs = bothHave { notes = "daedalus"; };
  nobodySaid = bothHave { };
  # What a home has already, whoever put it there: an app's module its own
  # configuration imports (`board`), and a container, an address, a database, a
  # data folder, a network, a sign-in and a secret that each belong to somebody
  # else. The folders beside it have the same names.
  board = import ../lib/manifest/discover.nix { inherit lib; } [ ./parts/modules ];
  settled =
    extra:
    (engine.lib.mkHost {
      hostName = "box";
      site = ../../example-host/site;
      modules = ./folders-taken;
      custom = ../../example-host/custom;
      hardware = ../../example-host/hardware-configuration.nix;
      extraModules = [
        ../../example-host/configuration.nix
        {
          inherit (board) imports;
          fleet = {
            moduleDefinitions.board = board.catalog.board.manifest;
            modules.board.enable = true;
            images = lib.genAttrs [
              "board"
              "board-rows"
              "board-quick"
              "badge"
              "lamp"
            ] (name: "docker.io/example/${name}:1:${lib.concatStrings (lib.replicate 64 "1")}");
          };
        }
      ]
      ++ extra;
    }).config;
  still = settled [ ];
  lampOn = {
    fleet.modules.lamp.enable = true;
  };
  lampOf =
    { config, mkRootlessContainer, ... }:
    let
      inherit
        (import ../lib/manifest/here.nix {
          inherit lib;
          inherit (config) fleet;
        })
        placeOf
        ;
      data =
        (placeOf "lamp" "data" {
          kind = "state";
          owner = "lamp";
        }).path;
    in
    {
      systemd.services.podman-lamp.script = "true";
      sops.secrets.lamp-key.sopsFile = ./folders.nix;
      virtualisation.oci-containers.containers.beside = mkRootlessContainer {
        image = "docker.io/example/beside:1@sha256:${lib.concatStrings (lib.replicate 64 "1")}";
      };
      fleet = {
        dnsHosts = [ "192.0.2.7 lamp.${config.fleet.baseDomain}" ];
        appDatabases.lamp = { };
        statePaths."${data}/old".uid = 0;
        networkRuns.beside.attachments = [ "iso-lamp" ];
        ssoClients.lamp.callbackURLs = [ "https://lamp.example.org/" ];
      };
    };
  # Switched on where nobody has any of it, it runs.
  alone = settled [ lampOn ];
  taken = settled [
    lampOn
    lampOf
  ];
  # A person chose the ranges of its networks, as the build tells them to.
  ranged = settled [
    lampOn
    {
      fleet.bridgeSubnets = lib.genAttrs [ "iso-lamp" "parts-lamp" "tools-lamp" "out-lamp" "own-lamp" ] (
        n: "10.9.${toString (lib.stringLength n)}${lib.substring 0 0 n}.0/24"
      );
    }
  ];
  # An app that is told who came has a network of its own, and nobody gave it one.
  told = settled [ { fleet.modules.badge.enable = true; } ];
  toldBeside = settled [
    lampOn
    { fleet.modules.badge.enable = true; }
  ];
  toldTwice = settled [
    {
      fleet.modules.badge.enable = true;
      fleet.bridgeSubnets.other = "10.128.0.0/10";
    }
  ];
  # Whatever a word is by the time it gets here, it is one word.
  hostile = home [
    {
      fleet.modules.notes.enable = true;
      fleet.images.notes = lib.mkForce "docker.io/example/notes:1; touch /x@sha256:${lib.concatStrings (lib.replicate 64 "1")}";
      fleet.appParts.asked.parts.asked.ready = {
        port = 80;
        path = "/a%b$c";
      };
    }
  ];
  ruleWord = import ../platform/lib/rule-word.nix { inherit lib; };
  coded = home (
    [ { fleet.folders.ours = lib.mkForce ours.source; } ] ++ ours.code ++ map folderModule ours.apps
  );
  none = home [ ];
  container = notes.virtualisation.oci-containers.containers.notes;
  said = config: lib.filter (lib.hasInfix "torn") config.warnings;
  whole = config: builtins.seq config.system.build.toplevel.drvPath true;
  policy =
    modules:
    import ../platform/lib/modules-lib.nix { inherit lib; } {
      source = builtins.toJSON {
        managedBy = "daedalus";
        version = 1;
        inherit modules;
      };
      declarations.notes = {
        enable = lib.mkEnableOption "notes";
        settings = lib.mkOption { type = lib.types.raw; };
      };
    };
  planOf = home: home.fleet.plans.${home.networking.hostName}.apps.pictures;
in
# Off, it is known and runs nothing.
assert none.fleet.moduleDefinitions.notes.name == "Notes";
assert !(none.virtualisation.oci-containers.containers ? notes);
# On, it runs the version of its own folder, for this kind of computer.
assert whole notes;
assert
  container.image
  == "docker.io/example/notes:1.4.0@sha256:${lib.concatStrings (lib.replicate 64 "1")}";
assert lib.elem "--memory=128m" container.extraOptions;
assert notes.fleet.webApps.notes.hostname == "notes.${notes.fleet.baseDomain}";
assert notes.fleet.webApps.notes.auth == "oidc";
assert notes.fleet.webApps.notes.authGroups == [ "admins" ];
assert lib.any (j: j.job_name == "notes") notes.fleet.prometheusScrapes;
assert baseNameOf notes.fleet.ssoClients.notes.logo == "icon.svg";
assert notes.fleet.planned.notes.settings.language == "es";
assert lib.any (
  w: w == "Notes has no setting \"langauge\", so what the site says of it does nothing"
) notes.warnings;
# Its page asks it alone, and gets no more than it takes.
assert notes.fleet.daedalus.callsTable.services."notes.s0".address == "notes:8080";
assert notes.fleet.daedalus.callsTable.calls.notes.all.take.late.count == "notes";
assert !(none.fleet.daedalus.callsTable.calls ? notes);
# The control plane is told of it as of any other.
assert notes.fleet.export.domains.catalog.data != none.fleet.export.domains.catalog.data;
# A part behind a question runs while the answer is yes. A no takes it away and
# leaves what it kept where it was.
assert whole found && whole plain;
assert found.virtualisation.oci-containers.containers ? pictures-find;
assert plain.virtualisation.oci-containers.containers ? pictures;
assert !(plain.virtualisation.oci-containers.containers ? pictures-find);
assert lib.attrNames (planOf plain).runs == [ "pictures" ];
assert lib.attrNames plain.fleet.statePaths == lib.attrNames found.fleet.statePaths;
assert (planOf plain).folders == (planOf found).folders;
# What runs is still what the app says it is, and nobody has to enter what only
# that part asks for.
assert engine.lib.checkAppWorkloads (picturesOf asked { find = false; });
assert engine.lib.checkAppWorkloads (picturesOf locked { find = false; });
assert !((planOf (picturesOf locked { find = false; }).config).secrets or { } ? key);
# A wrong one says why. Notes runs as if it were not there.
assert whole beside;
assert beside.virtualisation.oci-containers.containers ? notes;
assert lib.length (said beside) > 0;
assert lib.any (lib.hasInfix "Did you mean \"name\"?") beside.warnings;
assert lib.elem "empty: add app.json, which says what this app is" beside.warnings;
assert lib.elem "sealed: \"code/\" is only for folders that come with Daedalus" beside.warnings;
assert lib.any (lib.hasInfix "\"linked\" is a link to somewhere else") beside.warnings;
assert !(beside.fleet.moduleDefinitions ? torn || beside.fleet.moduleDefinitions ? sealed);
# One that is on stops the build with its sentence and the way on.
assert !(builtins.tryEval (whole broken)).success;
assert lib.length (refused broken) == 1;
assert lib.hasPrefix "torn is on and cannot run, so nothing was changed. " (
  lib.head (refused broken)
);
assert lib.hasInfix "Did you mean \"name\"?" (lib.head (refused broken));
assert lib.hasSuffix ". Mend it, or switch the app off." (lib.head (refused broken));
# Names that meet are sentences of the second folder, and the first is what it is.
assert whole met;
assert met.fleet.folders.index.apps.notes.folder == "desk/notes";
assert lib.all (lib.hasInfix "/desk/notes/")
  meeting.options.fleet.modules.notes.enable.declarations;
assert lib.hasSuffix "/desk/notes/icon.svg" met.fleet.ssoClients.notes.logo;
assert !(met.fleet.folders.index.apps ? notes-db || met.fleet.folders.index.apps ? settings);
assert lib.any (lib.hasInfix "already an app called notes") met.warnings;
assert lib.any (lib.hasInfix "the name notes-db is already taken by a part of notes") met.warnings;
assert lib.any (lib.hasInfix "Daedalus itself uses the name settings") met.warnings;
# What the home wrote down says whose the name is, and the other one waits. When
# nobody wrote it and the app is on, neither is taken for the other.
assert refused isTheirs == [ ] && whole isTheirs;
assert isTheirs.fleet.moduleDefinitions.notes.name == "Their notes";
assert
  builtins.readFile isTheirs.fleet.ssoClients.notes.logo
  == builtins.readFile ./folders-twice/notes/icon.svg;
assert refused isOurs == [ ] && whole isOurs;
assert isOurs.fleet.moduleDefinitions.notes.name == "Notes";
assert lib.length (refused nobodySaid) == 1;
assert lib.hasInfix "write \"from\": \"own\" to keep yours" (lib.head (refused nobodySaid));
# A folder that is off never stops the build, whatever its name is: also not one
# with the name of a module that is on, which goes on as it was.
assert refused still == [ ] && whole still;
assert still.virtualisation.oci-containers.containers ? board-database;
assert lib.any (lib.hasInfix "There is already an app called board.") still.warnings;
assert lib.any (lib.hasInfix "the name board-cache is already taken by a part of board")
  still.warnings;
# On, it takes nothing from anybody: Nix would make one of the two and say nothing.
assert refused alone == [ ] && alone.virtualisation.oci-containers.containers ? lamp;
assert refused ranged == [ ] && ranged.virtualisation.oci-containers.containers ? lamp;
assert !(taken.virtualisation.oci-containers.containers ? lamp);
assert lib.length (refused taken) == 1;
assert lib.assertMsg (lib.all
  (what: lib.hasInfix " is already taken by ${what}. " (lib.head (refused taken)))
  [
    "another container"
    "another address"
    "another database"
    "another app's data"
    "another network"
    "another app's sign-in"
    "another secret"
  ]
) (lib.head (refused taken));
# One that is told who came needs no line anywhere else. Its network is the same
# whatever else is here, and never somebody else's.
assert refused told == [ ];
assert lib.elem "iso-badge" (
  map (s: lib.head (lib.splitString ":" s)) told.fleet.networkPlan.badge.attachments
);
assert told.fleet.bridgeSubnets.iso-badge == toldBeside.fleet.bridgeSubnets.iso-badge;
assert !(still.fleet.bridgeSubnets ? iso-badge);
assert lib.any (
  says: lib.hasPrefix "The network between badge and the proxy, " says && lib.hasInfix " (other)" says
) (refused toldTwice);
# One word stays one word, in a script, a unit and a rule.
assert lib.hasPrefix "'docker.io/example/notes:1; touch /x@"
  hostile.virtualisation.oci-containers.containers.notes.image;
assert lib.hasSuffix " asked 80 '/a%%b$$c'"
  hostile.systemd.services.asked-ready.serviceConfig.ExecStart;
assert ruleWord "/a" == "`/a`";
assert ruleWord "/a`) || Host(`b" == "\"/a`) || Host(`b\"";
# Code among ours is imported by its name alone, and the reader saw the same.
assert coded.environment.variables.CLOCK_FIXTURE == "imported";
assert
  map (path: lib.removePrefix "${toString ./folders-ours}/" (toString path)) ours.code
  == lib.concatLists (
    lib.mapAttrsToList (
      _: e:
      lib.optional (lib.elem "code/nix/module.nix" (e.code or [ ])) "${e.folder}/code/nix/module.nix"
    ) coded.fleet.folders.index.apps
  );
# What we know of it is there, and no build gets it.
assert builtins.pathExists ./folders-ours/clock/AGENTS.md;
assert builtins.pathExists "${ours.source}/clock/app.json";
assert !(builtins.pathExists "${ours.source}/clock/AGENTS.md");
# What the site chose for it reaches it whole, to be looked at with its words.
assert
  (policy {
    notes = {
      enabled = true;
      settings.anything = 1;
    };
  }).modules.notes == {
    enable = true;
    settings.anything = 1;
  };
pkgs.runCommand "folders" { } "touch $out"
