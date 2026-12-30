# The module pages this box's UI is built with (D19, wave 6.6.3), by module
# id: the engine's in nix/modules/<id>/page/, `code/page/` in a folder with an
# app.json (or nix/stacks/<id>/page/), the
# host's in its config's modules/<id>/page/ (fleet.daedalus.modulePages, from
# lib.mkHost). Read by the browser bundle the controller serves
# (controller.nix).
{ lib, config }:
let
  pagesUnder =
    root:
    lib.concatMapAttrs (
      id: kind:
      let
        # A folder with an app.json has it with its code.
        there = lib.filter builtins.pathExists [
          (root + "/${id}/code/page")
          (root + "/${id}/page")
        ];
      in
      lib.optionalAttrs (kind == "directory" && there != [ ]) { ${id} = lib.head there; }
    ) (builtins.readDir root);
in
pagesUnder ../../modules // pagesUnder ../../stacks // config.fleet.daedalus.modulePages
