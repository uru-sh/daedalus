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
  dirs = at: lib.attrNames (lib.filterAttrs (_: kind: kind == "directory") (builtins.readDir at));
  has = at: file: builtins.pathExists (at + "/${file}");
  folders = if root == null || !builtins.pathExists root then [ ] else dirs root;
  isGroup = name: has (root + "/${name}") "group.json";
  mine = lib.filter (name: all || isGroup name || has (root + "/${name}") "app.json") folders;
  inGroup =
    group:
    map (id: {
      inherit id group;
      dir = root + "/${group}/${id}";
    }) (lib.filter (id: has (root + "/${group}/${id}") "app.json") (dirs (root + "/${group}")));
  # Where each app is, by the name of its folder, which is its ID.
  found = lib.concatMap (
    name:
    if isGroup name then
      inGroup name
    else
      lib.optional (has (root + "/${name}") "app.json") {
        id = name;
        dir = root + "/${name}";
      }
  ) mine;
  old = lib.filter (name: !(lib.elem name mine) && has (root + "/${name}") "module.json") folders;
  # What we know of an app is for whoever works on it, and makes nothing build again.
  known = map (dir: lib.fileset.maybeMissing (dir + "/AGENTS.md")) (
    map (name: root + "/${name}") mine ++ map (app: app.dir) found
  );
  fileset = lib.fileset.difference (lib.fileset.unions (
    map (name: root + "/${name}") mine ++ map (name: root + "/${name}/module.json") old
  )) (lib.fileset.unions known);
in
{
  apps = found;
  # The one thing Nix has to see for itself, since what is imported cannot wait
  # for a program: a module among an app's own code, which only ours can have.
  # A check holds it against the index (tests/folders.nix).
  code = lib.filter builtins.pathExists (map (app: app.dir + "/code/nix/module.nix") found);
  # What the reader walks: these, and of the older ones the file that takes a
  # name (17.10). Nothing else here makes it read again.
  inherit fileset;
  source = if mine ++ old == [ ] then null else lib.fileset.toSource { inherit root fileset; };
}
