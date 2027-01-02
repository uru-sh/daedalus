{ pkgs }:
let
  inherit (pkgs) lib;
  planner = import ../platform/lib/exit-placement.nix { inherit lib; };
  exits = {
    north = { };
    south = { };
  };
  worker = {
    app = "jobs";
    exit = "north";
    eligible = [
      "north"
      "south"
    ];
  };
  runs = {
    a = worker;
    b = worker;
    fixed.exit = "south";
  };
  inherit (planner { inherit exits runs; }) resolve;
  all.apps.jobs.exit = "south";
  one = all // {
    runs.a.exit = "north";
  };
  change = {
    old = resolve { };
    new = resolve one;
  };
  rejects = x: !(builtins.tryEval x).success;
  invalid = x: rejects (resolve x);
  listeners =
    ports:
    planner {
      inherit exits;
      runs = {
        a = worker // {
          tcpListeners = ports;
        };
        b = worker // {
          exit = "south";
          tcpListeners = [ 3000 ];
        };
      };
    };
  partial = planner {
    inherit exits;
    runs = runs // {
      b = removeAttrs worker [ "eligible" ];
    };
  };
in
assert
  change.old.a.restartByExit == {
    north = [ ];
    south = [ "a" ];
  };
assert
  change.new.b.restartByExit == {
    north = [ "b" ];
    south = [ ];
  };
assert change.new.fixed.restartByExit == { south = [ ]; };
assert ((listeners [ 3000 ]).resolve { }).a.exit == "north";
assert ((listeners [ 3000 ]).resolve { }).a.restartByExit == { north = [ ]; };
assert rejects ((listeners [ 3000 ]).resolve all);
assert rejects ((listeners [ 3000 ]).resolve { runs.a.exit = "south"; });
assert rejects ((listeners [ 8000 ]).resolve { });
assert rejects ((listeners [ 8001 ]).resolve { });
assert rejects (
  (listeners [
    4000
    4000
  ]).resolve
    { }
);
assert ((listeners [ 4000 ]).resolve all).a.exit == "south";
assert change.old.a.source == "module";
assert change.new.a.source == "run" && change.new.a.appOverride == "south";
assert change.new.b.source == "app" && change.new.b.default == "north";
assert rejects (partial.resolve all).a;
assert invalid { runs.fixed.exit = "north"; };
assert invalid { runs.deleted.exit = "north"; };
assert invalid { apps.deleted.exit = "north"; };
assert invalid { runs.a.exit = null; };
assert invalid { runs.a = { }; };
assert invalid {
  runs.a = {
    exit = "north";
    typo = true;
  };
};
assert invalid { app = { }; };
assert invalid { apps = [ ]; };
assert invalid (one // { apps.jobs.exit = "unknown"; });
assert rejects (resolve {
  runs.b.exit = "unknown";
});
assert rejects (
  (planner {
    inherit runs;
    exits.north = { };
  }).resolve
    { }
);
pkgs.runCommand "exit-placement" { } "touch $out"
