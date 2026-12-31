# What a server can switch on beside its apps: the doors that keep their
# version, the VPN exits' links, and the one list of user numbers. `host` has
# them all on (all-modules), `plain` none.
{
  pkgs,
  host,
  plain,
}:
let
  inherit (pkgs) lib;
  c = host.config;
  p = plain.config;
  plan = c.fleet.networkPlan;
  attached = run: link: lib.any (lib.hasPrefix "${link}:ip=") plan.${run}.attachments;
  inherit (c.fleet.vpnLinks) readers;
  doors = lib.attrNames c.fleet.doors.apps;

  # The list alone, with containers made up here.
  numbers =
    {
      rows ? { },
      containers ? { },
    }:
    map (a: a.message) (
      lib.filter (a: !a.assertion)
        (lib.evalModules {
          modules = [
            ../platform/user-numbers.nix
            {
              options.assertions = lib.mkOption { type = lib.types.listOf lib.types.attrs; };
              options.virtualisation.oci-containers.containers = lib.mkOption {
                type = lib.types.attrsOf lib.types.attrs;
              };
              config.virtualisation.oci-containers.containers = containers;
              config.fleet.userNumbers = rows;
            }
          ];
        }).config.assertions
    );
  says = words: list: lib.length list == 1 && lib.hasInfix words (lib.head list);
in
# Off until a host says so.
assert !(p.environment.etc ? "containers/registries.conf.d/50-docker-hub-mirror.conf");
assert lib.all (row: row.updatable) (lib.attrValues p.fleet.imageUpdates);

# With nobody at home the doors keep their version. The others move on.
assert lib.length doors == 4;
assert lib.all (app: !c.fleet.imageUpdates.${app}.updatable) doors;
assert lib.any (row: row.updatable) (lib.attrValues c.fleet.imageUpdates);
assert lib.all (unit: lib.elem unit c.fleet.doors.units) (
  map (app: "podman-${app}.service") doors
  ++ [
    "ddclient.timer"
    "sshd*"
  ]
);

# Both exits have their readers; the one that only a row makes serves nobody.
assert lib.length (lib.attrNames readers) == 4;
# This exit keeps no files, so the file store is not at the end of it.
assert !c.fleet.vpnEgress.gluetun.bucketLink;
assert
  lib.attrNames (lib.filterAttrs (role: r: attached r.run "gluetun-${role}") readers) == [
    "metrics"
    "pg"
    "proxy"
  ];
assert attached readers.metrics.run "vpn-spare-metrics";
assert lib.all (role: !(attached readers.${role}.run "vpn-spare-${role}")) (
  lib.attrNames (removeAttrs readers [ "metrics" ])
);
assert c.virtualisation.oci-containers.containers.vpn-spare.ports == [ ];

# The list of user numbers.
assert numbers { } == [ ];
assert says "alice and bob both have 3001" (numbers {
  rows = {
    alice = 3001;
    bob = 3001;
  };
});
assert says "container alice runs as 3001:3001" (numbers {
  containers.alice.user = "3001:3001";
});
# A row for one container does not cover another.
assert says "container bob" (numbers {
  rows.alice = 3001;
  containers.bob.user = "3001";
});
assert
  numbers {
    rows.alice = 3001;
    containers = {
      alice.user = "3001:3001";
      image.user = "999:999";
      root.user = null;
      control.user = "64004:64004";
    };
  } == [ ];
pkgs.runCommand "ways-in" { } "touch $out"
