{
  pkgs,
  root,
  # The module pages the browser bundle carries, by module id
  # (nix/stacks/daedalus/module-pages-lib.nix): the same the app's image has.
  pages ? { },
}:
let
  inherit (pkgs) lib pnpm_11 nodejs_24;
  lockName = import (root + "/nix/lib/lock-name.nix");
  files = lib.fileset.toSource {
    inherit root;
    fileset = lib.fileset.unions (
      map (file: root + "/${file}") [
        "ui/package.json"
        "ui/pnpm-lock.yaml"
        "ui/pnpm-workspace.yaml"
        "ui/tsconfig.json"
        "ui/tsr.config.json"
        "ui/public"
        "ui/src"
        "controller-web"
        "look"
      ]
      ++ [
        # The pictures in dots of apps and of who runs models.
        (lib.fileset.fileFilter (file: lib.hasSuffix ".dots.txt" file.name) (root + "/nix/modules"))
        (lib.fileset.fileFilter (file: lib.hasSuffix ".dots.txt" file.name) (root + "/nix/providers"))
      ]
    );
  };
  # Each page folder at ui/src/module-pages/<id>/, where the UI finds it
  # (ui/src/lib/modules/pages.ts), copied the way the image's context is.
  src =
    if pages == { } then
      files
    else
      pkgs.runCommand "daedalus-controller-assets-src" { } ''
        ${pkgs.bash}/bin/bash ${root + "/nix/stacks/daedalus/host/page-context.sh"} ${files} "$out" ${
          lib.escapeShellArgs (
            lib.mapAttrsToList (
              id: dir:
              "${id}=${
                builtins.path {
                  path = dir;
                  name = "daedalus-page-${id}";
                }
              }"
            ) pages
          )
        }
      '';
in
pkgs.stdenvNoCC.mkDerivation (final: {
  pname = "daedalus-controller-assets";
  version = "1";
  inherit src;
  pnpmRoot = "ui";
  pnpmDeps = pkgs.fetchPnpmDeps {
    pnpm = pnpm_11;
    # Its name is made of this alone, not of the version.
    pname = lockName "daedalus-pages" (root + "/ui/pnpm-lock.yaml");
    inherit (final) version;
    src = final.src + "/ui";
    fetcherVersion = 4;
    hash = "sha256-3VWO8zw9PfCgIgS024RIdSm7eRLfvCglf5twlAz1Yxo=";
  };
  nativeBuildInputs = [
    nodejs_24
    pnpm_11
    pkgs.pnpmConfigHook
  ];
  buildPhase = "node controller-web/build.mjs";
  installPhase = "mv ui/dist/controller $out";
})
