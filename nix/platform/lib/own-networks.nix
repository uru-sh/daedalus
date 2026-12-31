# Which networks each container is really on, once every app has its own
# (platform/own-networks/). Pure: the declared attachments in, the real ones out.
#
# The home's own containers stay where they are. Every other one leaves the
# networks many share, and what was asked of it there comes to it: the door,
# the database, whoever reads its numbers. An app that asks another one meets it
# on a network of the two, so those that one app asks do not meet each other.
# Where some parts of an app have the internet and some have not, whoever comes
# only for the first is on the network those have, and never meets the others.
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
  # a network of one app already (`iso-`, `parts-`, `tools-`) -> that app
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

  placed = lib.mapAttrs (
    id: r:
    let
      own = ownOf r.app;
      names = lib.unique (lib.concatMap aliases (lib.filter (s: shared ? ${bridgeOf s}) r.attachments));
      # A closed app is on its own network alone, and who met it elsewhere
      # comes there.
      still = lib.filter (s: !(private ? ${bridgeOf s} && isClosed private.${bridgeOf s})) r.attachments;
      kept = lib.filter (s: !(shared ? ${bridgeOf s})) still;
      open = lib.any (s: !lib.elem (bridgeOf s) closed) kept;
    in
    if isHome id then
      # The door comes to an app's own network while it runs, and is not made
      # anew for it.
      lib.filter (s: !visits id (bridgeOf s)) r.attachments
    else if !moves id then
      still
    else
      # The first open one carries the way out. Beside a part that has none it
      # is always there, for whoever comes to this one alone.
      kept
      ++ lib.optional (r.internet && (!open || isClosed r.app)) (
        join (outOf r.app) (lib.optionals (isClosed r.app) names)
      )
      ++ [ (join own names) ]
  ) runs;

  meet = a: b: lib.intersectLists (map bridgeOf placed.${a}) (map bridgeOf placed.${b}) != [ ];
  linkOf =
    a: b:
    # A dot: no app has one in its name, so no other two come to the same.
    "link-${
      lib.concatStringsSep "." (
        lib.sort lib.lessThan [
          a
          b
        ]
      )
    }";
  # Those a run asks that are no container of the home, and that it does not
  # meet: on a closed app's own network, or on one that stays.
  linked =
    id:
    lib.optionals (moves id) (
      lib.filter (
        to:
        runs ? ${to}
        && !isHome to
        && runs.${to}.alone
        && runs.${to}.app != runs.${id}.app
        && !lib.elem id (visitors runs.${to}.app)
        && !meet id to
      ) runs.${id}.peers
    );
  linksOf = id: map (to: linkOf runs.${id}.app runs.${to}.app) (linked id);
  attachments = lib.mapAttrs (id: all: all ++ lib.unique (linksOf id)) placed;
  # link -> whom it was made for, who comes to it.
  links = lib.zipAttrsWith (_: lib.foldl' (a: b: a // b) { }) (
    lib.concatMap (
      id:
      map (to: {
        ${linkOf runs.${id}.app runs.${to}.app} = lib.optionalAttrs (
          !lib.elem (linkOf runs.${id}.app runs.${to}.app) (linksOf to)
        ) { ${to} = [ ]; };
      }) (linked id)
    ) (lib.attrNames runs)
  );

  # Who was on a closed app's old networks from outside it: they come to its own.
  visitors =
    app:
    lib.optionals (isClosed app) (
      lib.filter (id: lib.any (b: (private.${b} or null) == app) on.${id}) (lib.attrNames runs)
    );

  # Whoever has to be on a network of the app besides its parts: network ->
  # run -> the names it is called by there.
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
            part = id;
          }) shared.${b}
        ) (shares id);
      called = map (h: {
        name = h.host;
        for = [ h.part ];
        value = lib.concatMap aliases (lib.filter (s: bridgeOf s == h.bridge) (specs.${h.host} or [ ]));
      }) (lib.concatMap hostsOf moved);
      # Another app is met on a link.
      asked = lib.filter (id: !(runs ? ${id}) || isHome id || !runs.${id}.alone) (
        lib.concatMap (id: runs.${id}.peers) moved
      );
      askers = lib.filter (id: lib.any (p: lib.elem p moved) runs.${id}.peers) (
        lib.filter (id: !moves id) (lib.attrNames runs)
      );
      # The parts it asks, or that ask it, or that it was beside on a network of
      # the app.
      with' =
        id:
        lib.filter (
          part:
          lib.elem id runs.${part}.peers
          || lib.elem part runs.${id}.peers
          || lib.any (b: (private.${b} or null) == app && lib.elem b on.${part}) on.${id}
        ) moved;
      plain = map (id: {
        name = runs.${id}.owner;
        value = [ ];
        for = with' id;
      }) (lib.filter (id: runs ? ${id}) (visitors app ++ asked ++ askers));
      # Those that already meet on a network that stays.
      met = id: lib.any (meet id) moved;
      all = lib.filter (h: runs ? ${h.name} && runs.${h.name}.alone && !lib.elem h.name mine) (
        called ++ lib.filter (h: !met h.name) plain
      );
      hosts = lib.mapAttrs (
        _: hs:
        let
          parts = lib.concatMap (h: h.for) hs;
        in
        {
          names = lib.unique (lib.concatMap (h: h.value) hs);
          # A closed part it is there for is on the own network alone.
          network =
            if isClosed app && parts != [ ] && lib.all (id: runs.${id}.internet) parts then
              outOf app
            else
              ownOf app;
        }
      ) (lib.groupBy (h: h.name) all);
    in
    lib.filterAttrs (network: there: network == ownOf app || there != { }) (
      lib.genAttrs [ (ownOf app) (outOf app) ] (
        network: lib.mapAttrs (_: h: h.names) (lib.filterAttrs (_: h: h.network == network) hosts)
      )
    );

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
  # Of two apps, one of which asks the other: closed.
  links = lib.attrNames links;
  apps = lib.mapAttrs (app: ids: {
    network = ownOf app;
    runs = lib.filter moves ids;
    # A part of it has no internet, and this is all it has.
    closed = isClosed app;
  }) own;
  # network -> container -> its names there: those that join it while they run.
  joins =
    lib.zipAttrsWith (_: lib.foldl' (a: b: a // b) { }) (
      lib.mapAttrsToList (id: all: stay { ${id} = all; }) on
    )
    // lib.concatMapAttrs (app: _: comes app) own
    // links;
  open = map outOf (
    lib.filter (app: lib.any (id: lib.elem (outOf app) (map bridgeOf placed.${id})) apps.${app}) (
      lib.attrNames own
    )
  );
}
