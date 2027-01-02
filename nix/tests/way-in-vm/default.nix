# The way in from the internet on a Debian: `cloudflared` under the agent, with
# the home closed to it. A container cannot show that: the wall is the
# system's own and needs a real one.
#
# The maker's program is started once as it is, to see that it lives in the
# room it is given. Then a pretend one (pretend.go) stands in its place, which
# tries every way into the home and writes down how each ended, and once takes
# more memory than it gets. The internet is
# a pretend one too: a second network inside the computer, with the address of
# a public name server. Cloudflare is there as well, as far as a visit goes:
# what somebody asks of it comes down the line that the program holds to it,
# and so to the agent's own front and to an app.
#
# Not a flake check (no VM builds in CI):
# `nix build --no-link .#vmtest-way-in-internet -L`.
{ pkgs, agent }:
let
  inherit (pkgs) lib;
  disk = (import ../remove-vm/disk.nix { inherit pkgs; }).debian;
  images = import ../parts-vm-image.nix { inherit pkgs; };
  said = lib.mapAttrsToList (k: v: "${k} = ${builtins.toJSON "${v}"}\n");
  # Two apps that each answer with a page; `keyed` open to whoever has their key.
  app = keyed: id: {
    name = id;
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
      name = "${id}.example.org";
      who = if lib.elem id keyed then "keyed" else "devices";
    };
  };
  plan =
    keyed:
    pkgs.writeText "plan.json" (
      builtins.toJSON {
        version = 4;
        machine = "desk";
        timezone = "Europe/Lisbon";
        homes = {
          "app/board#web" = 1;
          "app/shelf#web" = 1;
        };
        apps = lib.genAttrs [ "board" "shelf" ] (app keyed);
      }
    );
  inherit (import ./pretend.nix { inherit pkgs; }) real pretend note;
in
pkgs.testers.runNixOSTest {
  name = "way-in-internet";
  skipTypeCheck = true;
  skipLint = true;
  # The one computer is no NixOS: the script starts it itself.
  nodes = { };
  testScript =
    lib.concatStrings (
      said {
        QEMU = "${pkgs.qemu_test}/bin";
        DISK = "${disk}/disk-image.qcow2";
        KERNEL = "${disk}/kernel";
        INITRD = "${disk}/initrd";
        AGENT = lib.getExe' agent "daedalus-agent";
        REAL = real;
        REAL_NOTE = note real;
        PRETEND = pretend;
        PRETEND_NOTE = note pretend;
        PLAN = plan [
          "board"
          "shelf"
        ];
        # The board is opened to its person's devices alone.
        PLAN_CLOSED = plan [ "shelf" ];
      }
      ++ said images.beside
    )
    + builtins.readFile ./internet.py
    + builtins.readFile ./test.py;
}
