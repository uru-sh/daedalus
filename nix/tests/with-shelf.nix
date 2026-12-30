# `host` and an app nobody has heard of, from its folder (folder-run/shelf): what
# a test says of any app is said of this one, so that it needs none of ours.
{
  lib,
  host,
  image ? "example.org/part-own-init:1@sha256:${lib.concatStrings (lib.replicate 64 "1")}",
}:
let
  put = import ../lib/manifest/folders-in.nix { inherit lib; } {
    root = ./folder-run;
    all = true;
  };
in
host.extendModules {
  modules = map (app: import ../lib/manifest/folder.nix app lib) put.apps ++ [
    {
      fleet = {
        folders.own = lib.mkAfter [ put.source ];
        modules.shelf.enable = true;
        images.shelf = image;
      };
    }
  ];
}
