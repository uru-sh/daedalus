# The versions a server has proven: how one gets into nix/tested/images.json
# (test.sh), that NixOS reads the file as it reads a host's own lock, and that no
# other file of `tree` writes a version of it (once.sh).
{
  pkgs,
  host,
  tree,
}:
let
  inherit (pkgs) lib;
  read = import ../../platform/lib/tested-images.nix { inherit lib; };
  shipped = read (builtins.readFile ../../tested/images.json);
  # The first apps that a server has another for, and their own manifests.
  others = read (
    builtins.toJSON { images = (lib.importJSON ../../tested/images.json).withoutServer; }
  );
  home = ../../../agent/src/controller/home;
  offered = map (app: app.id) (lib.importJSON (home + "/starters.json")).apps;
  own = pin: (lib.importJSON (home + "/${pin}.json")).components;
  digest = "sha256:" + lib.concatStrings (lib.replicate 64 "e");
  entry = {
    repository = "ghcr.io/a/demo";
    tag = "v1";
    inherit digest;
    download.amd64 = 4;
    before = [ ];
  };
  one = e: read (builtins.toJSON { images.demo = e; });
  catalog = import ../../lib/manifest/catalog.nix { inherit lib; } [ ../../modules ];
  folders = import ../../lib/manifest/folders-in.nix { inherit lib; } { root = ../../modules; };
  # A folder's images are held under its ID, and under both for a part of it.
  ofFolder =
    app:
    lib.mapAttrsToList (
      thing: t: lib.nameValuePair (if thing == app.id then thing else "${app.id}-${thing}") t.from.at
    ) (lib.importJSON (app.dir + "/app.json")).things;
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
assert (one entry).demo == "ghcr.io/a/demo:v1@${digest}";
assert lib.all (e: !(builtins.tryEval (one e)).success) [
  (entry // { digest = "sha256:12"; })
  (removeAttrs entry [ "tag" ])
];
# Each is an image a public module names, of those that are here.
assert lib.all (pin: !(public ? ${pin}) || lib.hasPrefix "${public.${pin}}:" shipped.${pin}) (
  lib.attrNames shipped
);
assert lib.all (
  pin:
  lib.elem pin offered
  && lib.any (c: c.pin or "" == pin && lib.hasPrefix "${c.repository}:" others.${pin}) (
    lib.attrValues (own pin)
  )
) (lib.attrNames others);
# Each first app has one version.
assert lib.all (id: (shipped ? ${id}) != (others ? ${id})) offered;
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
    ];
    PROVE = ../../tested/prove.sh;
    CURL = ./curl.sh;
    ONCE = ./once.sh;
  }
  ''
    bash ${./test.sh}
    bash ${./once-test.sh}
    bash $ONCE ${tree}
    touch $out
  ''
