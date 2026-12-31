# One Postgres for several apps, as app-db has it and as the agent may one day
# (Daedalus 1.0, D59). The roles and databases are made by app-db's own
# bootstrap, in rootless podman. Two questions:
#   - an app is refused at another's database: and what does it still see;
#   - an app comes, so its network is joined to the Postgres that runs: does
#     that one go on. And when one of its processes is killed, how long is
#     everybody without it.
# What it finds is printed as FOUND.
#
# Not a flake check (no VM builds in CI). Run it by hand:
# `nix build --no-link .#vmtest-shared-postgres -L`.
{
  pkgs,
  # The image of a Postgres, as its makers publish it.
  database,
}:
let
  image =
    pkgs.runCommand "postgres.tar"
      {
        nativeBuildInputs = [ pkgs.skopeo ];
      }
      "skopeo copy --insecure-policy --tmpdir $TMPDIR dir:${database.dir} docker-archive:$out:postgres:test";
  bootstrap = pkgs.writeShellApplication {
    name = "bootstrap";
    runtimeInputs = [
      pkgs.openssl
      pkgs.podman
    ];
    # The text is app-db's, checked where it is built.
    checkPhase = "";
    text = builtins.readFile ../modules/app-db/assets/bootstrap.sh;
  };
in
pkgs.testers.runNixOSTest {
  name = "shared-postgres";
  skipTypeCheck = true;
  skipLint = true;
  nodes.machine = {
    virtualisation.memorySize = 2048;
    virtualisation.diskSize = 4096;
    virtualisation.podman.enable = true;
    environment.systemPackages = [
      bootstrap
      pkgs.openssl
    ];
    users.users.alice = {
      isNormalUser = true;
      uid = 1000;
      linger = true;
      autoSubUidGidRange = true;
    };
  };
  testScript = ''
    IMAGE = "${image}"
  ''
  + builtins.readFile ./shared-postgres-vm.py;
}
