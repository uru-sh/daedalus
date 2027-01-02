# What people bring to an app, on a clean Debian that keeps a home (remove-vm/):
# on another disk, which fills up, is pulled while the app runs, is away at a
# start and comes back. And the disk of a Mac's apps, which grows before they
# start, with the power going while it does: the file system and its line in
# `fstab` are the ones of the small Linux (agent/macos/linux/image.sh).
#
# Not a flake check (no VM builds in CI):
# `nix build --no-link .#vmtest-library -L`.
{ pkgs, agent }:
let
  inherit (pkgs) lib;
  images = import ../parts-vm-image.nix { inherit pkgs; };
  inherit (import ../remove-vm/disk.nix { inherit pkgs; }) debian;
  said = lib.mapAttrsToList (k: v: "${k} = ${builtins.toJSON "${v}"}\n");
  line =
    lib.findFirst (lib.hasInfix "virtio-data") (throw "image.sh has no line for the apps' disk")
      (lib.splitString "\n" (builtins.readFile ../../../agent/macos/linux/image.sh));
  versions = pkgs.writeText "versions.json" (
    builtins.toJSON {
      format = 1;
      things.shelf = {
        version = "1";
        builds.linux-x64 = {
          digest = "sha256:${lib.last (lib.splitString "@sha256:" images.own.reference)}";
          size = 5000000;
        };
      };
    }
  );
  # The test's app, and people bring films to it.
  folder = pkgs.runCommand "shelf" { nativeBuildInputs = [ pkgs.jq ]; } ''
    cp -r ${../folder-run/shelf} $out
    chmod -R +w $out
    jq '.runs.shelf.folders.films = "/films" | .folders.films.keeps = "library"' \
      ${../folder-run/shelf/app.json} > $out/app.json
    cp ${versions} $out/versions.json
  '';
in
pkgs.testers.runNixOSTest {
  name = "library";
  skipTypeCheck = true;
  skipLint = true;
  # The computers are no NixOS: the script starts them itself.
  nodes = { };
  testScript =
    lib.concatStrings (
      said {
        QEMU = "${pkgs.qemu_test}/bin";
        DISK = "${debian}/disk-image.qcow2";
        KERNEL = "${debian}/kernel";
        INITRD = "${debian}/initrd";
        AGENT = lib.getExe' agent "daedalus-agent";
        FOLDER = folder;
        FSTAB = lib.replaceStrings [ "$user" ] [ "uru-apps" ] line;
      }
      ++ said images.beside
    )
    + builtins.readFile ./test.py;
}
