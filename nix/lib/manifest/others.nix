# What an app that is a folder would take from somebody else in this home. Nix
# makes one thing of two that have one name and says nothing, so what is there
# already is asked of the same home without any app of a folder
# (`fleet.folders.alone`): every module, the home's own code, the apps built
# here and the core, with nothing of a folder in it. Two folders are held
# against each other by the reader (agent/folders/src/root.rs).
{ lib }:
let
  inherit (import ./folders.nix { inherit lib; }) folders;
  inherit (import ./parts.nix { inherit lib; }) partName;
  bridgeOf = spec: lib.head (lib.splitString ":" spec);
in
{
  # The home without them, by what a thing is.
  there = config: rec {
    inherit (config) fleet;
    units = config.systemd.services;
    secrets = config.sops.secrets;
    # Name on the network -> whose.
    addresses =
      lib.listToAttrs (
        lib.concatMap (
          line: map (name: lib.nameValuePair name "another address") (lib.tail (words line))
        ) fleet.dnsHosts
      )
      // lib.mapAttrs' (id: w: lib.nameValuePair w.hostname id) (
        lib.filterAttrs (_: w: w.hostname != null) fleet.webApps
      );
    words = line: lib.filter (w: w != "") (lib.splitString " " line);
    joined = lib.genAttrs (lib.concatMap (r: map bridgeOf r.attachments) (
      lib.attrValues fleet.networkRuns
    )) (_: null);
    bridges = fleet.bridgeSubnets // joined;
    # Folders somebody made, or shows to a container.
    paths = lib.unique (
      lib.attrNames fleet.statePaths
      ++ lib.filter (lib.hasPrefix "/") (
        lib.concatMap (c: map bridgeOf c.volumes) (
          lib.attrValues config.virtualisation.oci-containers.containers
        )
      )
    );
  };

  # What of `m`, the app `id`, is taken: a name, and who has it.
  taken =
    {
      others,
      fleet,
      placeOf,
    }:
    id: m:
    let
      has =
        attrs: name: what:
        lib.optional (attrs ? ${name}) { inherit name what; };
      runs = map (partName id) (lib.attrNames m.runs);
      needs = offer: lib.any (n: (n.offer or null) == offer) (lib.attrValues m.needs);
      web = m.services.web or null;
      address = "${fleet.site.labels.${id} or web.host or id}.${fleet.baseDomain}";
      # A place the site chose is a person's word, and not the folder's.
      own = lib.filterAttrs (name: f: !(f ? owner) && (fleet.places.${id}.${name}.at or null) == null) (
        folders m
      );
      inside = below: path: path == below || lib.hasPrefix "${below}/" path;
      meets =
        name: f:
        let
          place =
            (placeOf id name {
              inherit (f) kind;
              owner = id;
            }).path;
          # All that is called like the app is its own; above that is everybody's.
          mine = dirOf place;
        in
        lib.any (other: inside place other || inside mine other && inside other place) others.paths;
    in
    lib.concatMap (
      run:
      lib.optional (others.units ? "podman-${run}") {
        name = run;
        what = "another container";
      }
    ) runs
    ++ lib.optionals (web != null) (
      lib.optional (others.addresses ? ${address}) {
        name = address;
        what = others.addresses.${address};
      }
      ++ has others.fleet.webApps id "another address"
    )
    ++ lib.optionals (needs "database") (has others.fleet.appDatabases id "another database")
    ++ map (name: {
      name = "${id}/${name}";
      what = "another app's data";
    }) (lib.attrNames (lib.filterAttrs meets own))
    ++ lib.concatMap (bridge: has others.bridges bridge "another network") [
      "iso-${id}"
      "parts-${id}"
      "tools-${id}"
    ]
    # Only one that somebody is on: a range alone is what a person gave the app.
    ++ lib.concatMap (bridge: has others.joined bridge "another network") [
      "out-${id}"
      "own-${id}"
    ]
    ++ lib.optionals (m ? assistants) (
      has others.fleet.services.connectors m.assistants.name "other tools for assistants"
    )
    ++ lib.optionals (web.signIn or null == "box" || m.clients != { }) (
      has others.fleet.ssoClients id "another app's sign-in"
    )
    ++ lib.concatMap (name: has others.secrets "${id}-${name}" "another secret") (
      lib.attrNames (lib.filterAttrs (_: s: s.source == "entered") m.secrets)
    );
}
