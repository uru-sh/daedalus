# The versions a server has proven: how one gets into nix/tested/list.json
# (test.sh), that NixOS reads the file as it reads a host's own lock, and that no
# other file of `tree` writes a version of it (once.sh). What signs it: sign-test.sh.
{
  pkgs,
  host,
  tree,
}:
let
  inherit (pkgs) lib;
  read = import ../../platform/lib/tested-images.nix { inherit lib; };
  list = lib.importJSON ../../tested/list.json;
  shipped = read "linux-x64" list;
  digest = "sha256:" + lib.concatStrings (lib.replicate 64 "e");
  # One of them, in a version made up here.
  pin = lib.head (lib.attrNames shipped);
  thing = {
    version = "1";
    from = "${public.${pin}}:v1";
    builds.linux-x64 = {
      inherit digest;
      size = 4;
    };
  };
  one = id: t: read "linux-x64" (list // { things.${id} = t; });
  # The apps that are folders, one of them in a group with a program beside it.
  inFolders = import ../../platform/lib/tested-images.nix {
    inherit lib;
    modules = ./apps;
  } "linux-x64" (list // { things = lib.mapAttrs (_: from: thing // { inherit from; }) at; });
  at = {
    clock = "ghcr.io/b/clock:1";
    lamp = "ghcr.io/b/lamp:1";
    lamp-db = "ghcr.io/b/db:1";
  };
  catalog = import ../../lib/manifest/catalog.nix { inherit lib; } [ ../../modules ];
  folders = import ../../lib/manifest/folders-in.nix { inherit lib; } { root = ../../modules; };
  thingsOf = app: (lib.importJSON (app.dir + "/app.json")).things or { };
  # A folder's images are held under its ID, and under both for a part of it.
  ofFolder =
    app:
    lib.mapAttrsToList (
      thing: t: lib.nameValuePair (if thing == app.id then thing else "${app.id}-${thing}") t.from.at
    ) (thingsOf app);
  public = lib.listToAttrs (
    lib.concatMap ofFolder folders.apps
    ++ lib.concatMap (
      m:
      map (c: lib.nameValuePair c.pin c.repository) (
        lib.filter (c: c ? pin && c ? repository) (lib.attrValues (m.manifest.components or { }))
      )
    ) (lib.attrValues catalog)
  );
  inherit (host.config.fleet) images;
  locked = host.config.fleet.site.lockedImages;
in
assert one pin thing == { ${pin} = "${public.${pin}}:v1@${digest}"; };
assert inFolders == lib.mapAttrs (_: from: "${from}@${digest}") at;
# What is no image of the public catalog, and what has no build for this processor.
assert one "demo" thing == { };
assert one pin (thing // { builds.linux-arm64 = thing.builds.linux-x64; }) == { };
assert !(builtins.tryEval (one pin (thing // { builds.linux-x64.digest = "sha256:12"; }))).success;
assert !(builtins.tryEval (read "linux-x64" (list // { format = 2; }))).success;
# Each is an image the public catalog names.
assert lib.all (pin: lib.hasPrefix "${public.${pin}}:" shipped.${pin}) (lib.attrNames shipped);
# Nothing else is in the list but the Linux of the Mac, and every folder of ours
# has a version there. A part of one that has none is left out.
assert lib.all (id: shipped ? ${id} || id == "mac-linux") (lib.attrNames list.things);
assert lib.all (app: thingsOf app == { } || shipped ? ${app.id}) folders.apps;
# A host's own choice stands; where it made none, the proven one.
assert lib.all (pin: images.${pin} == locked.${pin} or shipped.${pin}) (lib.attrNames shipped);
assert lib.all (pin: images.${pin} == locked.${pin}) (lib.attrNames locked);
assert lib.any (pin: !(locked ? ${pin})) (lib.attrNames shipped);
pkgs.runCommand "tested"
  {
    nativeBuildInputs = [
      pkgs.gitMinimal
      pkgs.jq
      pkgs.diffutils
      pkgs.gawk
      pkgs.openssl
    ];
    PROVE = ../../tested/prove.sh;
    NOTES = ../../tested/notes.jq;
    CURL = ./curl.sh;
    APPS = ./apps;
    ONCE = ./once.sh;
    SIGN = ../../tested/sign.sh;
    SIGNED = ../../../agent/src/node/tested/by-the-script.signed;
  }
  ''
    bash ${./test.sh}
    bash ${./once-test.sh}
    bash ${./sign-test.sh}
    bash $ONCE ${tree}
    touch $out
  ''
