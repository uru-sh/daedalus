# Every app on a network of its own, on a whole computer: the units of the test
# host word for word, a door in the proxy's place (with what the proxy's unit
# asks before and after its start), and a second computer that is outside. An app that
# says it needs no internet, and one that says nothing and comes later.
#
# Run it by hand: `./dev prove own-networks`. The scripts alone, without a
# virtual computer: agent/e2e-networks.sh.
{
  pkgs,
  host,
  discover,
}:
let
  inherit (pkgs) lib;
  images = import ../parts-vm-image.nix { inherit pkgs; };
  ours = import ../../lib/manifest/folders-in.nix { inherit lib; } { root = ./.; };
  found = discover [ ../parts/modules ];
  board = found.catalog.board.manifest;
  hostWith = hostOf true;
  hostOf =
    ownNetworks: changes:
    (host.extendModules {
      modules =
        found.imports
        ++ map (app: import ../../lib/manifest/folder.nix app lib) ours.apps
        ++ [
          {
            fleet = {
              folders.own = lib.mkAfter [ ours.source ];
              moduleDefinitions = { inherit board; };
              images = {
                quiet = images.plain.reference;
                board = images.plain.reference;
                board-quick = images.plain.reference;
                board-rows = images.own.reference;
              };
            };
          }
          {
            fleet.modules = changes;
            fleet = { inherit ownNetworks; };
          }
        ];
    }).config;
  quiet = hostWith { quiet.enable = true; };
  both = hostWith {
    quiet.enable = true;
    board.enable = true;
  };
  one = hostWith { board.enable = true; };
  # The way back: the networks they shared, as they were.
  off = hostOf false {
    quiet.enable = true;
    board.enable = true;
  };
  apps = quiet.fleet.appsUser;
  # An app's own units, and those of its networks.
  unitsOf =
    c: runs:
    let
      networks = map (s: "podman-network-${lib.head (lib.splitString ":" s)}-net") (
        lib.concatMap (id: c.fleet.ownNetworkPlan.attachments.${id}) runs
      );
      ready = lib.filter (n: c.systemd.units ? "${n}.service") (map (id: "${id}-ready") runs);
    in
    lib.genAttrs
      (map (n: "${n}.service") (lib.unique (map (id: "podman-${id}") runs ++ networks ++ ready)))
      (n: {
        inherit (c.systemd.units.${n}) text wantedBy;
      });
  parts = [
    "board"
    "board-cache"
    "board-database"
  ];
  given = c: more: {
    systemd.units = more // {
      "podman-rootless-ready.service" = {
        inherit (c.systemd.units."podman-rootless-ready.service") text wantedBy;
      };
      ${home} = {
        inherit (c.systemd.units.${home}) text wantedBy;
      };
    };
    environment.etc = lib.filterAttrs (n: _: n == "daedalus/own-networks") (
      lib.mapAttrs (_: f: { inherit (f) text; }) c.environment.etc
    );
    # What the door's own unit asks before and after its start.
    door = lib.mapAttrs (_: lib.filter (lib.hasInfix "own-networks")) {
      before = lib.toList (c.systemd.services."podman-${door}".serviceConfig.ExecStartPre or [ ]);
      after = lib.toList (c.systemd.services."podman-${door}".serviceConfig.ExecStartPost or [ ]);
    };
  };
  door = quiet.fleet.offers.door.run;
  # The network the home's own containers share with it.
  home = "podman-network-${door}-net.service";
  folders = map (v: lib.head (lib.splitString ":" v)) (
    lib.concatMap (n: both.virtualisation.oci-containers.containers.${n}.volumes) parts
  );
in
pkgs.testers.runNixOSTest {
  name = "own-networks";
  skipTypeCheck = true;
  skipLint = true;
  nodes.outside = {
    networking.firewall.enable = false;
    services.nginx = {
      enable = true;
      virtualHosts.outside.locations."/".return = "200 outside";
    };
  };
  nodes.machine =
    { config, ... }:
    {
      imports = [ images.machine ];
      options.now = lib.mkOption {
        type = lib.types.raw;
        default = given quiet (unitsOf quiet [ "quiet" ]);
      };
      config = lib.mkMerge [
        {
          users = import ../accounts.nix quiet;
          systemd.units = config.now.systemd.units;
          environment.etc = config.now.environment.etc;
          systemd.services = {
            state-paths = {
              wantedBy = [ "multi-user.target" ];
              serviceConfig = {
                Type = "oneshot";
                RemainAfterExit = true;
                ExecStart = "${pkgs.coreutils}/bin/install -d -o ${apps.user} -g ${apps.group} ${lib.escapeShellArgs folders}";
              };
            };
            door = {
              wantedBy = [ "multi-user.target" ];
              after = [
                "images-are-here.service"
                home
              ];
              wants = [ home ];
              environment = {
                HOME = apps.home;
                XDG_RUNTIME_DIR = apps.runtimeDir;
              };
              path = lib.mkForce [
                quiet.virtualisation.podman.package
                "/run/wrappers"
              ];
              script = "exec podman run --rm --replace --init --name ${door} --network ${door}-net ${images.plain.reference} page";
              serviceConfig = {
                User = apps.user;
                Group = apps.group;
                # As the real one: its image may come a moment later.
                Restart = "always";
                RestartSec = 1;
                ExecStartPre = config.now.door.before;
                ExecStartPost = [
                  "${pkgs.coreutils}/bin/sleep 3"
                  # It refuses whoever comes to the tunnel's port, as the proxy
                  # does a closed app once it has its rule.
                  "${lib.getExe quiet.virtualisation.podman.package} exec ${door} sh -c 'echo D:* >/refuse; httpd -p 8888 -c /refuse'"
                ]
                ++ config.now.door.after;
              };
            };
          };
        }
        {
          specialisation = {
            both.configuration.now = lib.mkForce (given both (unitsOf both ([ "quiet" ] ++ parts)));
            one.configuration.now = lib.mkForce (given one (unitsOf one parts));
            off.configuration.now = lib.mkForce (
              given off (
                unitsOf off ([ "quiet" ] ++ parts)
                // {
                  "own-networks-clean.service" = {
                    inherit (off.systemd.units."own-networks-clean.service") text wantedBy;
                  };
                }
              )
            );
          };
        }
      ];
    };
  testScript =
    "ACCOUNT = ${
      builtins.toJSON {
        inherit (apps) user group home;
        run = apps.runtimeDir;
      }
    }\nIMAGE = ${builtins.toJSON images.plain.reference}\nSIGN_IN = ${builtins.toJSON (lib.last (lib.splitString "/" quiet.fleet.sso.issuerUrl))}\nDOOR = ${builtins.toJSON door}\nDOOR_AT = ${builtins.toJSON "${lib.removeSuffix "0/24" quiet.fleet.bridgeSubnets.own-quiet}254"}\n"
    + builtins.readFile ../as-apps.py
    + builtins.readFile ./vm.py;
}
