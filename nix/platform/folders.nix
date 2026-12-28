# Every app that is a folder with an app.json, as its reader gives it
# (agent/folders): `daedalus-plan index` walks the folders while Nix
# evaluates, and says of each what it is, or why it is not here. A folder that
# is wrong is one warning, and never stops another.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  inherit (config) fleet;
  resolver = pkgs.callPackage ../pkgs/daedalus-plan.nix { };
  roots = [ fleet.folders.ours ] ++ fleet.folders.own;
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
            lib.concatMapStringsSep " " (r: if r == null then pkgs.emptyDirectory else r) roots
          } >$out"
      );
in
{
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
    index = lib.mkOption {
      type = lib.types.raw;
      internal = true;
      readOnly = true;
      description = "What the reader says of them all.";
      default = index;
    };
    gone = lib.mkOption {
      type = lib.types.str;
      internal = true;
      readOnly = true;
      description = "What is said of an app that is on and has no folder, with {name} in it.";
      default = index.gone or "The folder of {name} is gone, so it was stopped. Its data is still here";
    };
  };
  config = {
    fleet.moduleDefinitions = lib.mapAttrs (_: entry: entry.manifest) index.apps;
    warnings = map (p: p.says) index.problems;
  };
}
