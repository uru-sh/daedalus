# The versions a server has proven (nix/tested/list.json, written by
# `nix run .#prove-images`), each as a host's own lock names it: the images of
# the public catalog that have a build for `system` (`linux-x64`).
{ lib }:
system: list:
let
  modules = ../../modules;
  components =
    id:
    let
      file = modules + "/${id}/module.json";
    in
    lib.optionals (builtins.pathExists file) (lib.attrValues ((lib.importJSON file).components or { }));
  public = lib.genAttrs' (lib.filter (c: c ? pin && c ? repository) (
    lib.concatMap components (lib.attrNames (builtins.readDir modules))
  )) (c: lib.nameValuePair c.pin c.repository);
  here = lib.filterAttrs (id: thing: public ? ${id} && thing.builds ? ${system}) list.things;
  image =
    _: thing:
    let
      # `repository:tag`; a port has a slash after it.
      of = builtins.match "(.*):([^:/]*)" thing.from;
    in
    {
      repository = lib.elemAt of 0;
      tag = lib.elemAt of 1;
      inherit (thing.builds.${system}) digest;
    };
in
assert list.format == 1;
import ./image-lock.nix { inherit lib; } (
  builtins.toJSON {
    managedBy = "daedalus";
    version = 1;
    images = lib.mapAttrs image here;
  }
)
