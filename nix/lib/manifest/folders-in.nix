# The folders that say what they are in app.json: one for an app, or a
# group.json with its apps one level below. Nix only finds them and hands them
# to the reader (agent/folders, `daedalus-plan index`), which is the only thing
# that reads one. `all` takes every folder: in a home's own `apps/` one with
# nothing right in it is somebody's mistake, and is said.
{ lib }:
{
  root,
  all ? false,
}:
let
  named = kind: at: lib.attrNames (lib.filterAttrs (_: is: is == kind) (builtins.readDir at));
  dirs = named "directory";
  has = at: file: builtins.pathExists (at + "/${file}");
  there = root != null && builtins.pathExists root;
  folders = lib.optionals there (dirs root);
  # The reader says that a link is none of the home's.
  links = lib.optionals (there && all) (named "symlink" root);
  isGroup = name: has (root + "/${name}") "group.json";
  mine = lib.filter (name: all || isGroup name || has (root + "/${name}") "app.json") folders;
  inGroup =
    group:
    map (id: {
      inherit id group root;
      dir = root + "/${group}/${id}";
    }) (lib.filter (id: has (root + "/${group}/${id}") "app.json") (dirs (root + "/${group}")));
  # Where each app is, by the name of its folder, which is its ID. Of two with
  # one name the first is it, as for the reader.
  found = lib.concatMap (
    name:
    if isGroup name then
      inGroup name
    else
      lib.optional (has (root + "/${name}") "app.json") {
        inherit root;
        id = name;
        dir = root + "/${name}";
      }
  ) mine;
  # What we know of an app is for whoever works on it, and makes nothing build again.
  known = map (dir: lib.fileset.maybeMissing (dir + "/AGENTS.md")) (
    map (name: root + "/${name}") mine ++ map (app: app.dir) found
  );
  # Nor does the code of ours that is compiled in: whoever builds with it takes it.
  compiled = map (
    app:
    let
      code = file: lib.fileset.maybeMissing (app.dir + "/code/${file}");
    in
    lib.fileset.difference (code "") (
      lib.fileset.unions [
        (code "code.json")
        (code "nix")
      ]
    )
  ) (lib.optionals (!all) found);
  fileset = lib.fileset.difference (lib.fileset.unions (
    map (name: root + "/${name}") (mine ++ links)
  )) (lib.fileset.unions (known ++ compiled));
in
{
  apps = found;
  # The one thing Nix has to see for itself, since what is imported cannot wait
  # for a program: a module among an app's own code, which only ours can have.
  # A check holds it against the index (tests/folders.nix).
  code = lib.filter builtins.pathExists (map (app: app.dir + "/code/nix/module.nix") found);
  # What the reader walks. Nothing else here makes it read again.
  inherit fileset;
  source = if mine ++ links == [ ] then null else lib.fileset.toSource { inherit root fileset; };
}
