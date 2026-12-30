{ pkgs }:
let
  inherit (pkgs) lib;
  parse =
    source:
    import ../platform/lib/modules-lib.nix { inherit lib; } {
      inherit source;
      declarations.demo = {
        enable = lib.mkEnableOption "demo";
        console.enable = lib.mkEnableOption "console";
        label = lib.mkOption { type = lib.types.str; };
      };
      declarations.game.enable = lib.mkEnableOption "game";
    };
  doc = {
    managedBy = "daedalus";
    version = 1;
  };
  read = modules: parse (builtins.toJSON (doc // { inherit modules; }));
  off.enabled = false;
  on.enabled = true;
  valid = read {
    demo = on // {
      settings.label = "a:\"b";
      parts.console = true;
    };
    absent = off;
  };
  fails = value: !(builtins.tryEval (builtins.deepSeq value true)).success;
in
assert
  valid.modules == {
    demo = {
      enable = true;
      label = "a:\"b";
      console.enable = true;
    };
  };
# An app that is on and is not here any more is said, and stops nobody.
assert valid.gone == { absent = false; };
assert (read { absent = on; }).gone == { absent = true; };
# A module's own option owns its name; otherwise the platform reads the key
# (platform/site.nix), for a switched-off module too, and the module never
# sees it.
assert valid.platform == { };
assert
  let
    roster = [
      {
        name = "a";
        uuid = "u";
      }
    ];
    got = read {
      game = off // {
        settings = {
          players = roster;
          hiddenProjects = [ ];
          label = "play";
        };
      };
      absent = off // {
        settings.players = roster;
      };
    };
  in
  got.platform == {
    game = {
      players = roster;
      hiddenProjects = [ ];
      label = "play";
    };
  }
  && got.modules.game == { enable = false; };
# Whose an app is, as the home wrote it down: one of two words, for an app that
# is off or gone too.
assert
  (read {
    demo = on // {
      from = "own";
    };
    absent = off // {
      from = "daedalus";
    };
    game = on;
  }).from == {
    demo = "own";
    absent = "daedalus";
  };
assert fails
  (read {
    demo = on // {
      from = "theirs";
    };
  }).from;
assert fails (parse ''{"managedBy":"daedalus","version":1,"modules":{},"modules":{}}'');
assert fails (
  parse (
    builtins.toJSON (
      doc
      // {
        version = 2;
        modules = { };
      }
    )
  )
);
assert lib.all
  (
    entry:
    fails (read {
      demo = on // entry;
    })
  )
  [
    { enabled = 1; }
    { typo = true; }
    { settings.enable = false; }
    {
      settings.console.enable = true;
      parts.console = false;
    }
    { settings.envSopsFile = "file"; }
    { settings.label._type = "override"; }
    { settings.typo = true; }
    { parts.console = 1; }
    { parts.typo = true; }
  ];
pkgs.runCommand "module-policy" { } "touch $out"
