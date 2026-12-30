# The user numbers of the containers that run as a user we chose: one list, so
# that no two apps can open each other's files. On the host a number N is the
# user 99999+N. An image that brings its own user (1000, 999, 70) is not here.
#
# An app gives its row in its folder's `module.nix`, outside the switch that turns
# it on. A row stays when its app goes: files of it may still be there, and the next
# app would own them. The engine gives numbers from 2100 on, a home from 3000 on
# (in its own configuration); the lower ones are older.
{ config, lib, ... }:
let
  rows = config.fleet.userNumbers;
  # The part of the numbers that is ours to give. 64000 and up is the control
  # plane's own (stacks/daedalus).
  ours = n: n >= 2000 && n < 10000;
  owners = lib.groupBy (name: toString rows.${name}.number) (lib.attrNames rows);
  twice = lib.filterAttrs (_: names: lib.length names > 1) owners;
  numberOf =
    container:
    let
      m = builtins.match "([0-9]+)(:.*)?" (toString container.user);
    in
    if m == null then null else lib.toInt (lib.head m);
  unlisted = lib.filterAttrs (
    name: container:
    let
      n = numberOf container;
    in
    n != null
    && ours n
    && !lib.any (row: row.number == n && lib.elem name row.containers) (lib.attrValues rows)
  ) config.virtualisation.oci-containers.containers;
in
{
  options.fleet.userNumbers = lib.mkOption {
    type = lib.types.attrsOf (
      lib.types.coercedTo lib.types.int (number: { inherit number; }) (
        lib.types.submodule (
          { name, ... }:
          {
            options = {
              number = lib.mkOption {
                type = lib.types.ints.between 2000 9999;
                description = "The user inside the container, and its group.";
              };
              containers = lib.mkOption {
                type = lib.types.listOf lib.types.str;
                default = [ name ];
                description = "The containers that run as it. More than one only when they are parts of one app.";
              };
            };
          }
        )
      )
    );
    description = "Which user number each container of ours runs as. Two rows never have the same.";
  };

  config = {
    assertions =
      lib.mapAttrsToList (number: names: {
        assertion = false;
        message = "fleet.userNumbers: ${lib.concatStringsSep " and " names} both have ${number}. Each could open the other's files.";
      }) twice
      ++ lib.mapAttrsToList (name: container: {
        assertion = false;
        message = "The container ${name} runs as ${container.user}, and no row of fleet.userNumbers says so.";
      }) unlisted;
  };
}
