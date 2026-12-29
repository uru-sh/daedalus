# Discovery order is by ID, independent of root order. A native entry can
# explicitly order its imports. Helpers and assets are never executed.
{ lib }:
roots:
let
  catalog = import ./catalog.nix { inherit lib; } roots;
  # The folders with an app.json: read by a program, while the configuration is
  # evaluated (folder.nix). Of these Nix sees only the name.
  # Of a list of roots, the first is the one with folders: a home has one.
  folders =
    if roots == [ ] then
      {
        apps = [ ];
        source = null;
      }
    else
      import ./folders-in.nix { inherit lib; } { root = lib.head roots; };
  entries =
    root:
    lib.concatLists (
      lib.mapAttrsToList (
        id: kind:
        let
          dir = root + "/${id}";
          native = dir + "/module.nix";
          data = dir + "/module.json";
          hasNative = builtins.pathExists native;
          isFolder = builtins.pathExists (dir + "/app.json");
        in
        lib.optional (kind == "directory" && !isFolder && (hasNative || builtins.pathExists data)) {
          inherit id;
          value =
            assert lib.assertMsg (
              (catalog.${id}.manifest.kind or null) != "app" || hasNative == (catalog.${id}.manifest ? native)
            ) "${id}: native requirements and module.nix must agree";
            if hasNative then
              native
            else if catalog.${id}.manifest ? agent then
              lib.setDefaultModuleLocation (toString data) (import ./integration.nix catalog.${id}.manifest)
            else
              lib.setDefaultModuleLocation (toString data) (import ./render.nix dir);
        }
      ) (builtins.readDir root)
    );
  old = lib.foldl' (
    acc: e: if acc ? ${e.id} then throw "duplicate module: ${e.id}" else acc // { ${e.id} = e.value; }
  ) { } (lib.concatMap entries roots);
  # A name belongs to the first that has it, and the reader says so of the other.
  index =
    lib.listToAttrs (map (app: lib.nameValuePair app.id (import ./folder.nix app lib)) folders.apps)
    // old;
in
builtins.seq catalog {
  inherit catalog index folders;
  imports = lib.attrValues index;
}
