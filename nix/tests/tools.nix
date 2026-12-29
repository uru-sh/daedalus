# The list of tools on NixOS (platform/tools): what the list puts on this
# computer is on it, in that version, from the address in the tool's file and
# held to the fingerprint in the list. all-modules/tools.json is a real list:
# `nix build .#tools` builds each tool of it from its maker's own build.
{
  pkgs,
  host,
}:
let
  inherit (pkgs) lib;
  list = builtins.fromJSON (builtins.readFile ./all-modules/tools.json);
  toolLib = import ../platform/lib/tool-lib.nix { inherit lib pkgs; };
  files = lib.mapAttrs' (
    name: _:
    lib.nameValuePair (lib.removeSuffix ".json" name) (
      builtins.fromJSON (builtins.readFile (toolLib.files + "/${name}"))
    )
  ) (builtins.readDir toolLib.files);

  with' =
    tools:
    (host.extendModules {
      modules = [
        {
          fleet.tools.file = lib.mkForce (
            builtins.toFile "tools.json" (
              builtins.toJSON {
                format = 1;
                things = tools;
              }
            )
          );
          fleet.modules.t3code.enable = lib.mkForce false;
        }
      ];
    }).config;
  codex = list.things.codex;
  elsewhere = with' {
    codex = codex // {
      computers."0123456789abcdef" = "install";
    };
  };
  unknown = with' { nobody = codex; };
  noPrint = with' {
    codex = codex // {
      builds = { };
    };
  };

  cfg = host.config;
  inherit (cfg.fleet.tools) packages;
in
# Each tool of the engine is in the sample, so each is built by `.#tools`.
assert lib.attrNames files == lib.attrNames list.things;
assert lib.attrNames packages == lib.attrNames list.things;
assert lib.all (
  id:
  let
    p = packages.${id};
    said = list.things.${id};
  in
  p.version == said.version
  && p.name == "${id}-${said.version}"
  && lib.elem p cfg.environment.systemPackages
  && "sha256:${p.src.outputHash}" == said.builds.linux-x64.digest
  && p.src.outputHashAlgo == "sha256"
  && lib.all (lib.hasPrefix "https://") p.src.urls
) (lib.attrNames packages);
# One of another computer's is not put here.
assert elsewhere.fleet.tools.packages == { };
# A tool the engine has no file for stops the build, and so does a build
# without a fingerprint.
assert lib.any (a: !a.assertion && lib.hasInfix "nobody" a.message) unknown.assertions;
assert !(builtins.tryEval noPrint.fleet.tools.packages.codex.drvPath).success;
# T3 Code runs the list's, and starts the list's agents.
assert lib.hasInfix "/run/current-system/sw/bin/claude"
  cfg.environment.etc."t3code/policy.json".text;
# A new version of a tool restarts neither the control plane nor T3 Code.
assert !lib.elem packages.claude-code cfg.systemd.services.daedalus-controller.path;
assert !cfg.systemd.services.t3code.restartIfChanged;
pkgs.writeText "tools" "ok"
