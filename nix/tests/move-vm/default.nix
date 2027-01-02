# An installed computer goes to the new name (phase 16, card 16.8) on a clean
# Debian and a clean Ubuntu (24.04 and 26.04), with an app that runs and somebody's
# session: whole, and with its power gone at every step, one computer for each. And
# the same where the new program never says that it works.
#
# The agent is this tree's with the move switched on once a file is there
# (/var/test/go), shorter waits, and `power_cut` a real one: the n-th place takes
# the computer down, without a word to its disk. What starts is systemd's. Two
# tries and not three. The app ends when it is asked: one that takes its half minute
# was tried too, and makes this twice as long.
#
# Then six more: the disk full at the hand-over and after it, Uru taken off with its
# data kept and the old program installed again, a folder that is its own disk, and an
# address on the internet that goes along, or is there again under the old name.
#
# Not a flake check (no VM builds in CI):
# `nix build --no-link .#vmtest-move-debian -L`, `-ubuntu` and `-ubuntu-26`.
{ pkgs, agent }:
let
  inherit (pkgs) lib;
  images = import ../parts-vm-image.nix { inherit pkgs; };
  inherit (import ../remove-vm/disk.nix { inherit pkgs; }) debian ubuntu ubuntu-26;

  moving = agent.overrideAttrs (o: {
    pname = "agent-that-moves";
    # In a release `power_cut` is nothing.
    postPatch = (o.postPatch or "") + ''
      substituteInPlace names/src/called.rs \
        --replace-fail 'pub const ON: bool = false;' 'pub const ON: bool = true;'
      # What a release says beside it (controller/roster/bridge.rs); no home is here.
      substituteInPlace src/node/moving/mod.rs \
        --replace-fail 'if !ON || mine().is_new() || elsewhere()' \
          'if !std::path::Path::new("/var/test/go").exists() || mine().is_new() || elsewhere()' \
        --replace-fail 'Duration::from_secs(3600)' 'Duration::from_secs(2)' \
        --replace-fail 'Duration::from_secs(600)' 'Duration::from_secs(1)' \
        --replace-fail 'STEADY: Duration = Duration::from_secs(10)' 'STEADY: Duration = Duration::from_secs(1)' \
        --replace-fail 'm.works();' 'if !std::path::Path::new("/var/test/broken").exists() { m.works(); }'
      substituteInPlace src/node/moving/steps.rs \
        --replace-fail 'pub const TRIES: u32 = 3;' 'pub const TRIES: u32 = 2;' \
        --replace-fail 'watch: Duration::from_secs(120)' \
          'watch: Duration::from_secs(if Path::new("/var/test/broken").exists() { 6 } else { 120 })'
      substituteInPlace src/node/update/mod.rs \
        --replace-fail 'let mut wait = Duration::from_secs(30);' 'let mut wait = Duration::from_secs(2);' \
        --replace-fail 'wait = next_look(looked).min(moves);' 'wait = next_look(looked).min(moves).min(Duration::from_secs(5));'
      substituteInPlace src/util.rs \
        --replace-fail 'pub(crate) fn power_cut() {}' "$(cat ${./power-cut.rs})"
    '';
  });

  inherit (import ../way-in-vm/pretend.nix { inherit pkgs; }) pretend note;
  # One app that keeps rows, sees a person's own photos, and has films on another disk.
  board = {
    name = "Board";
    icon = "x";
    folders = {
      rows = {
        kind = "state";
        owner = "board";
        user = 70;
      };
      photos = {
        kind = "library";
        owner = "board";
      };
      films = {
        kind = "library";
        owner = "board";
      };
    };
    runs.database = {
      image = images.own.reference;
      environment = { };
      arguments = [ "rows" ];
      mounts = [
        {
          folder = "rows";
          target = "/data";
        }
        {
          folder = "photos";
          target = "/photos";
        }
        {
          folder = "films";
          target = "/films";
        }
      ];
    };
    addresses = { };
  };
  # And one with an address on the internet, for whoever has its key.
  shelf = {
    name = "Shelf";
    icon = "x";
    folders = { };
    runs.web = {
      image = images.plain.reference;
      environment = { };
      arguments = [ "page" ];
      mounts = [ ];
    };
    addresses.web = {
      run = "web";
      port = 8080;
      health = "/";
    };
    route = {
      address = "web";
      name = "shelf.example.org";
      who = "keyed";
    };
  };
  plan =
    homes: apps:
    pkgs.writeText "plan.json" (
      builtins.toJSON {
        version = 4;
        machine = "desk";
        timezone = "Europe/Lisbon";
        inherit homes apps;
      }
    );

  on =
    name: disk:
    pkgs.testers.runNixOSTest {
      name = "move-${name}";
      skipTypeCheck = true;
      skipLint = true;
      # The computers are no NixOS: the script starts them itself.
      nodes = { };
      testScript =
        lib.concatStrings (
          lib.mapAttrsToList (k: v: "${k} = ${builtins.toJSON "${v}"}\n") {
            QEMU = "${pkgs.qemu_test}/bin";
            DISK = "${disk}/disk-image.qcow2";
            KERNEL = "${disk}/kernel";
            INITRD = "${disk}/initrd";
            AGENT = "${moving}/bin/daedalus-agent";
            PLAN = plan { "app/board#database" = 1; } { inherit board; };
            PLAN_OPEN = plan {
              "app/board#database" = 1;
              "app/shelf#web" = 1;
            } { inherit board shelf; };
            PRETEND = pretend;
            PRETEND_NOTE = note pretend;
            JUDGE = ./judge.sh;
            inherit (images.beside) REGISTRY PUSH CURL;
          }
        )
        + builtins.readFile ../way-in-vm/internet.py
        + builtins.readFile ./test.py;
    };
in
{
  debian = on "debian" debian;
  ubuntu = on "ubuntu" ubuntu;
  ubuntu-26 = on "ubuntu-26" ubuntu-26;
}
