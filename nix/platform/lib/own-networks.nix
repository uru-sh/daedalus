# Which networks each container is really on, once every app has its own
# (platform/own-networks/). Pure: the declared attachments in, the real ones out.
#
# The home's own containers stay where they are. Every other one leaves the
# networks many share, and what was asked of it there comes to it: the door,
# the database, whoever reads its numbers, whom it asks.
{ lib }:
let
  inherit (import ./fleet-lib.nix { inherit lib; }) bridgeOf;
  words = spec: lib.tail (lib.splitString ":" spec);
  aliases =
    spec: lib.filter (lib.hasPrefix "alias=") (lib.concatMap (lib.splitString ",") (words spec));
  join =
    bridge: options:
    lib.concatStringsSep ":" (
      [ bridge ] ++ lib.optional (options != [ ]) (lib.concatStringsSep "," options)
    );
in
{
  # id -> { attachments; peers (runs it calls); app; internet; owner (whose
  # network it is in); alone (it has a network of its own, or can have one) }
  runs,
  # a network many share -> those on it for the sake of the others
  shared,
  # the home's own containers
  home,
  # a network of one app already (`iso-`, `parts-`) -> that app
  private,
  # those with no way out
  closed,
}:
let
  isHome = id: lib.elem id home;
  specs = lib.mapAttrs (_: r: r.attachments) runs;
  on = lib.mapAttrs (_: map bridgeOf) specs;
  shares = id: lib.filter (b: shared ? ${b}) on.${id};
  apps = lib.groupBy (id: runs.${id}.app) (
    lib.filter (id: !isHome id && runs.${id}.alone) (lib.attrNames runs)
  );
  # A home's container on the network of an app, and not that app itself.
  visits = id: b: isHome id && private ? ${b} && private.${b} != runs.${id}.app;
  ownOf = app: "own-${app}";
  outOf = app: "out-${app}";
  # One part that needs no internet closes the network all its parts meet on.
  isClosed = app: lib.any (id: !runs.${id}.internet) (apps.${app} or [ ]);
  moves = id: !isHome id && runs.${id}.alone && (shares id != [ ] || isClosed runs.${id}.app);

  attachments = lib.mapAttrs (
    id: r:
    let
      own = ownOf r.app;
      names = lib.unique (lib.concatMap aliases (lib.filter (s: shared ? ${bridgeOf s}) r.attachments));
      kept = lib.filter (
        s:
        let
          b = bridgeOf s;
        in
        !(shared ? ${b}) && !(isClosed r.app && (private.${b} or null) == r.app)
      ) r.attachments;
      open = lib.any (s: !lib.elem (bridgeOf s) closed) kept;
    in
    if isHome id then
      # The door comes to an app's own network while it runs, and is not made
      # anew for it.
      lib.filter (s: !visits id (bridgeOf s)) r.attachments
    else if !moves id then
      r.attachments
    else
      # The first open one carries the way out.
      kept ++ lib.optional (r.internet && !open) (outOf r.app) ++ [ (join own names) ]
  ) runs;

  # Whoever has to be on a network of its own besides the app: run -> the
  # names it is called by there.
  comes =
    app:
    let
      mine = apps.${app};
      moved = lib.filter moves mine;
      hostsOf =
        id:
        lib.concatMap (
          b:
          map (host: {
            inherit host;
            bridge = b;
          }) shared.${b}
        ) (shares id);
      called = map (h: {
        name = h.host;
        value = lib.concatMap aliases (lib.filter (s: bridgeOf s == h.bridge) (specs.${h.host} or [ ]));
      }) (lib.concatMap hostsOf moved);
      # Who was on the app's old network from outside it.
      visitors = lib.optionals (isClosed app) (
        lib.filter (id: lib.any (b: (private.${b} or null) == app) on.${id}) (lib.attrNames runs)
      );
      asked = lib.concatMap (id: runs.${id}.peers) moved;
      askers = lib.filter (id: lib.any (p: lib.elem p moved) runs.${id}.peers) (
        lib.filter (id: !moves id) (lib.attrNames runs)
      );
      plain = map (id: {
        name = runs.${id}.owner;
        value = [ ];
      }) (lib.filter (id: runs ? ${id}) (visitors ++ asked ++ askers));
      # Those that already meet on a network that stays.
      met =
        id:
        lib.any (
          m: lib.intersectLists (map bridgeOf attachments.${id}) (map bridgeOf attachments.${m}) != [ ]
        ) moved;
      all = lib.filter (h: runs ? ${h.name} && runs.${h.name}.alone && !lib.elem h.name mine) (
        called ++ lib.filter (h: !met h.name) plain
      );
    in
    lib.mapAttrs (_: hs: lib.unique (lib.concatMap (h: h.value) hs)) (lib.groupBy (h: h.name) all);

  # The home's containers on an app's `iso-` or `parts-` network.
  stay = lib.concatMapAttrs (
    id: all:
    lib.genAttrs (lib.filter (b: visits id b && !isClosed private.${b}) all) (_: {
      ${id} = [ ];
    })
  );
  own = lib.filterAttrs (app: ids: lib.any moves ids) apps;
in
{
  inherit attachments;
  # app -> is it closed: no part of it has the internet
  apps = lib.mapAttrs (app: ids: {
    network = ownOf app;
    runs = lib.filter moves ids;
    # Not one part has the internet.
    closed = lib.all (id: !runs.${id}.internet) ids;
  }) own;
  # network -> container -> its names there: those that join it while they run.
  joins =
    lib.zipAttrsWith (_: lib.foldl' (a: b: a // b) { }) (
      lib.mapAttrsToList (id: all: stay { ${id} = all; }) on
    )
    // lib.mapAttrs' (app: _: lib.nameValuePair (ownOf app) (comes app)) own;
  open = map outOf (
    lib.filter (app: lib.any (id: lib.elem (outOf app) attachments.${id}) apps.${app}) (
      lib.attrNames own
    )
  );
}
