# Hosts that follow their own inputs keep their own package and module pins.
{
  engine,
  nixpkgs,
  nixpkgs-unstable,
  sops-nix,
}:
{
  site,
  hardware,
  hostName,
  modules ? null,
  custom ? null,
  system ? "x86_64-linux",
  revision ? null,
  specialArgs ? { },
  extraModules ? [ ],
}:
let
  inherit (nixpkgs) lib;
  private = import ./manifest/discover.nix { inherit lib; } (lib.optional (modules != null) modules);
  public = import ./manifest/catalog.nix { inherit lib; } [
    ../modules
    ../stacks
  ];
  # The home's own apps: `apps/` beside its documents. A name belongs to the
  # first who has it: ours, then its modules, then these. Of the others the
  # reader says what to do.
  apps = import ./manifest/folders-in.nix { inherit lib; } {
    root = site + "/apps";
    all = true;
  };
  ours = import ./manifest/folders-in.nix { inherit lib; } { root = ../modules; };
  ids = folders: lib.genAttrs (map (app: app.id) folders.apps) (_: null);
  taken = public // ids ours;
  # Two with code of their own cannot both be imported.
  conflicts = builtins.attrNames (
    builtins.intersectAttrs taken (removeAttrs private.index (lib.attrNames (ids private.folders)))
  );
  # readDir sees the flake snapshot. Only explicit entry points are modules.
  entries =
    dir: entry: topLevel:
    if dir == null then
      [ ]
    else
      lib.concatLists (
        lib.mapAttrsToList (
          name: kind:
          let
            path = dir + "/${name}";
          in
          if kind == "directory" && builtins.pathExists (path + "/${entry}") then
            [ (path + "/${entry}") ]
          else
            lib.optional (topLevel && kind == "regular" && lib.hasSuffix ".nix" name) path
        ) (builtins.readDir dir)
      );
in
assert lib.assertMsg (
  conflicts == [ ]
) "duplicate module IDs: ${lib.concatStringsSep ", " conflicts}";
lib.nixosSystem {
  inherit system;
  specialArgs = specialArgs // {
    inherit nixpkgs nixpkgs-unstable;
    enginePath = "${engine}/nix";
  };
  modules = [
    engine.nixosModules.default
    hardware
  ]
  ++ extraModules
  ++ [
    sops-nix.nixosModules.sops
    (import ../providers/vpn/exits.nix (site + "/network.json"))
    {
      fleet.folders.own = [
        private.folders.source
        apps.source
      ];
      fleet.moduleDefinitions = lib.mapAttrs (_: entry: entry.manifest) private.catalog;
      fleet.site.source = site;
      # Over the one the installer wrote in configuration.nix.
      networking.hostName = lib.mkOverride 90 hostName;
      system.configurationRevision = revision;
      fleet.daedalus.engineRevision = engine.rev or null;
      # Each private module's own page (D19), built into a `local` image.
      fleet.daedalus.modulePages = lib.mapAttrs (_: entry: entry.dir + "/page") (
        lib.filterAttrs (_: entry: builtins.pathExists (entry.dir + "/page")) private.catalog
      );
    }
  ]
  ++ lib.attrValues (
    removeAttrs (
      lib.listToAttrs (
        map (app: lib.nameValuePair app.id (import ./manifest/folder.nix app lib)) apps.apps
      )
      // private.index
    ) (lib.attrNames taken)
  )
  ++ entries custom "default.nix" true;
}
