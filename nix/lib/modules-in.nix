# The modules of a folder: every `<name>.nix`, and `<name>/<name>.nix`, in the
# order of their names. A name that ends in `-lib` is a library somebody imports, and whatever
# else a folder holds is a part of a module beside it, which imports it.
#
# The order is a part of every server: lists of options are joined in it. So
# `places` gives another name to sort by to the few that never stood in theirs.
# Dropping one reorders each server's programs and restarts its message bus: do
# that with a change that needs a reboot anyway.
{ lib }:
places: dir:
let
  found = lib.concatLists (
    lib.mapAttrsToList (
      name: kind:
      let
        own = "${name}/${name}.nix";
      in
      if kind == "directory" then
        lib.optional (builtins.pathExists (dir + "/${own}")) {
          inherit name;
          file = own;
        }
      else
        lib.optional (lib.hasSuffix ".nix" name && !(lib.hasSuffix "-lib.nix" name)) {
          inherit name;
          file = name;
        }
    ) (builtins.readDir dir)
  );
  place = m: places.${m.name} or m.name;
in
assert lib.assertMsg (
  lib.subtractLists (map (m: m.name) found) (lib.attrNames places) == [ ]
) "modules-in.nix: a place for a module that is not in ${toString dir}";
map (m: dir + "/${m.file}") (lib.sort (a: b: place a < place b) found)
