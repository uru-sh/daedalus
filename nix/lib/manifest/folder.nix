# One app's folder as a module. What it says is read while the configuration is
# evaluated (../../platform/folders.nix), and an option cannot wait for that:
# so every app has the same two, and whatever the folder says decides only what
# is made of them. A folder that is not whole makes nothing, and says why.
#
# An app that is on keeps running as it was while its folder is wrong. A build
# cannot keep one app of the system before, so there is none until the folder is
# mended or the app is off.
{
  id,
  dir,
  root,
  ...
}:
lib:
lib.setDefaultModuleLocation
  # The owner of what it defines is read from this path (inventory.nix).
  (
    if baseNameOf (dirOf dir) == "modules" then
      "${toString dir}/app.json"
    else
      "${toString dir}/modules/${id}/app.json"
  )
  (
    { config, lib, ... }:
    let
      inherit (config) fleet;
      cfg = fleet.modules.${id};
      inherit (fleet.folders) index;
      whole = index.apps ? ${id};
      # The name is an app's that is no folder: the switch and all else is its.
      another = fleet.folders.others ? ${id};
      wrong = map (p: p.says) (lib.filter (p: baseNameOf p.folder == id) index.problems);
      entry = index.apps.${id};
      # Ours and one of theirs have the name, and nobody said which it is.
      which =
        whole
        && !(fleet.folders.written ? ${id})
        && entry.from == "daedalus"
        && lib.any (p: p.from == "own" && baseNameOf p.folder == id) index.problems;
      # This module may be ours, and the app theirs.
      its = lib.findFirst (at: at != null && builtins.pathExists "${at}/${entry.folder}/app.json") root (
        lib.optionals (entry.from == "own") fleet.folders.own
      );
      m = entry.manifest;
      # One whose code is in the agent has a switch here, and what its manifest says.
      runs = m.kind == "app";
      settings = lib.mapAttrs (name: s: cfg.settings.${name} or s.default) m.settings;
      unknown = lib.attrNames (removeAttrs cfg.settings (lib.attrNames m.settings));
      # A part that waits for a need waits for a version too. One the person
      # said yes to does not.
      always = lib.filterAttrs (_: r: !(r ? when) || settings.${r.when} or false == true) m.runs;
      pins = map (r: m.components.${r.component}.pin) (lib.attrValues always);
      unmet = removeAttrs entry.unmet fleet.done;
      # Why it does not run here, though its folder is right.
      stops =
        if whole then
          lib.optional (!lib.all (pin: fleet.images ? ${pin}) pins) entry.noVersion
          ++ lib.attrValues unmet
          ++ fleet.folders.taken id m
        else
          wrong;
    in
    {
      options.fleet.modules.${id} = {
        # Bare, so that another app of this name can say more of the same switch.
        enable = lib.mkOption { type = lib.types.bool; };
        settings = lib.mkOption {
          type = lib.types.attrsOf lib.types.raw;
          default = { };
          description = "What the site chose, by the names in the app's own folder.";
        };
      };
      config = lib.mkMerge [
        {
          # Below what such an app says of its own.
          fleet.modules.${id}.enable = lib.mkOverride 1600 false;
          assertions = [
            {
              assertion = another || !cfg.enable || stops == [ ];
              message = "${id} is on and cannot run, so nothing was changed. ${lib.concatStringsSep ". " stops}. Mend it, or switch the app off.";
            }
            {
              assertion = another || !cfg.enable || !which;
              message = "${id} is on, and both Daedalus and your home have an app called that. Nothing was changed. In site/modules.json, beside \"enabled\" of ${id}, write \"from\": \"own\" to keep yours, or \"from\": \"daedalus\" for ours.";
            }
          ];
        }
        (lib.mkIf whole (
          lib.mkMerge [
            {
              fleet.placeable = lib.mkIf runs {
                ${id} = {
                  inherit settings;
                  files = { };
                };
              };
              # Under what a host locked, and under the versions a server proved.
              fleet.images = lib.mapAttrs (_: lib.mkOverride 1100) entry.images;
            }
            (lib.mkIf cfg.enable {
              warnings = map (
                name: "${m.name} has no setting \"${name}\", so what the site says of it does nothing"
              ) unknown;
            })
            (lib.mkIf (cfg.enable && !fleet.folders.alone && stops == [ ] && m ? calls) {
              fleet.daedalus.calls.${id} = m.calls;
            })
            (lib.mkIf (cfg.enable && runs && !fleet.folders.alone && stops == [ ]) (
              import ./planned.nix { inherit config lib; } {
                inherit id settings;
                inherit (m) secrets;
                files = { };
                logo = "${its}/${entry.folder}/${entry.icon}";
                asset = file: throw "${id}: ${file} is not in its app.json";
              }
            ))
          ]
        ))
      ];
    }
  )
