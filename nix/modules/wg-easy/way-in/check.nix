# The way in as a host switches it on. `host` has it on (all-modules), `plain`
# has not. What it does is shown on two computers by vm.nix.
{
  pkgs,
  host,
  plain,
}:
let
  inherit (pkgs) lib;
  c = host.config;
  units = plain.config.systemd.services;
  inherit (c.fleet.modules.wg-easy.wayIn) settings;
  entry = lib.attrNames (lib.filterAttrs (_: app: app.entry) c.fleet.doors.apps);
in
# Off until a host says so.
assert !(units ? way-in) && !(units ? way-in-yield);

# Its values are the host's own; it watches every app that lets a person in by
# itself, this one first.
assert settings.WG_CONF == "${c.fleet.stateRoot}/wg-easy/wg0.conf";
assert lib.hasPrefix "podman-wg-easy.service " settings.ENTRY_UNITS;
assert lib.length entry == 3;
assert
  lib.naturalSort (lib.splitString " " settings.ENTRY_UNITS)
  == lib.naturalSort (map (app: "podman-${app}.service") entry);

# Wanted by the app's unit, never a part of it: switching it on restarts no app.
assert c.systemd.services.way-in-yield.wantedBy == [ "podman-wg-easy.service" ];
assert !(lib.hasInfix "way-in" c.systemd.units."podman-wg-easy.service".text);
assert lib.elem "way-in.service" c.fleet.doors.units;
pkgs.runCommand "way-in" { } "touch $out"
