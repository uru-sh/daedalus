# Every app that is a folder with an app.json, as its reader gives it
# (agent/folders): `daedalus-plan index` walks the folders while Nix
# evaluates, and says of each what it is, or why it is not here. A folder that
# is wrong is one warning, and never stops another.
{
  config,
  lib,
  pkgs,
  options,
  extendModules,
  ...
}:
let
  inherit (config) fleet;
  resolver = pkgs.callPackage ../pkgs/daedalus-plan.nix { };
  roots = [ fleet.folders.ours ] ++ fleet.folders.own;
  # Every app of this home that is no folder, whoever brought it: the engine's,
  # the home's own modules and those its configuration imports itself. Each has
  # its name first.
  others =
    let
      said = options.fleet.moduleDefinitions;
    in
    (lib.mergeDefinitions said.loc said.type said.definitionsWithLocations).mergedValue;
  compare = import ../lib/manifest/others.nix { inherit lib; };
  # The computers of today's NixOS homes (agent/folders, `PLATFORMS`).
  platform = if pkgs.stdenv.hostPlatform.isAarch64 then "linux-arm64" else "linux-x64";
  index =
    if lib.all (r: r == null) roots then
      {
        apps = { };
        problems = [ ];
      }
    else
      lib.importJSON (
        pkgs.runCommand "folders.json"
          {
            preferLocalBuild = true;
            allowSubstitutes = false;
          }
          "${lib.getExe resolver} index ${platform} ${
            builtins.toFile "told.json" (
              builtins.toJSON {
                inherit others;
                from = fleet.folders.written;
              }
            )
          } ${lib.concatMapStringsSep " " (r: if r == null then pkgs.emptyDirectory else r) roots} >$out"
      );
in
{
  # Added to what everybody else said, which the reader is told first.
  options.fleet.moduleDefinitions = lib.mkOption {
    apply = all: all // lib.mapAttrs (_: entry: entry.manifest) index.apps;
  };
  options.fleet.folders = {
    ours = lib.mkOption {
      type = lib.types.raw;
      internal = true;
      default = null;
      description = "The folders that come with the engine, as the reader walks them.";
    };
    own = lib.mkOption {
      type = lib.types.listOf lib.types.raw;
      internal = true;
      default = [ ];
      description = "The home's own, in the same shape: `apps/` beside the site's documents.";
    };
    written = lib.mkOption {
      type = lib.types.attrsOf lib.types.str;
      internal = true;
      default = { };
      description = "Whose an app is, `daedalus` or `own`, as the site wrote it down (`from` in modules.json).";
    };
    index = lib.mkOption {
      type = lib.types.raw;
      internal = true;
      readOnly = true;
      description = "What the reader says of them all.";
      default = index;
    };
    others = lib.mkOption {
      type = lib.types.raw;
      internal = true;
      readOnly = true;
      description = "The apps of this home that are no folder, by ID.";
      default = others;
    };
    alone = lib.mkOption {
      type = lib.types.bool;
      internal = true;
      default = false;
      description = "This is the home without what its folders make, to see what everybody else has.";
    };
    taken = lib.mkOption {
      type = lib.types.raw;
      internal = true;
      readOnly = true;
      description = "What of an app somebody else in this home has: its sentences, by its ID and manifest.";
      default =
        let
          others = compare.there (extendModules { modules = [ { fleet.folders.alone = true; } ]; }).config;
          inherit (import ../lib/manifest/here.nix { inherit lib fleet; }) placeOf;
        in
        id: m:
        map (t: lib.replaceStrings [ "{folder}" "{name}" "{what}" ] [ id t.name t.what ] index.meets) (
          compare.taken { inherit others fleet placeOf; } id m
        );
    };
    gone = lib.mkOption {
      type = lib.types.str;
      internal = true;
      readOnly = true;
      description = "What is said of an app that is on and has no folder, with {name} in it.";
      default = index.gone or "The folder of {name} is gone, so it was stopped. Its data is still here";
    };
  };
  config.warnings = map (p: p.says) index.problems;
}
