# "Run Memos on studio" (Daedalus 1.0 card 11.6), for real, between two
# computers: a home, whose controller is the example host's own unit over
# empty folders, and `studio`, any Linux with the agent. A person signs in at
# the home, lets the computer in and puts an app of the catalog on it, one
# with a database and a secret made where it runs. It is opened by name; it
# outlives the home, and the power going on either side at any moment; and it
# is taken off, first with its data kept, then with nothing left.
#
# The images are the real ones, from a registry on `studio` that stands for
# docker.io and ghcr.io.
#
# Not a flake check (no VM builds in CI). Run it by hand:
# `nix build --no-link .#vmtest-put-app -L`.
{
  pkgs,
  host,
  agent,
  # real-life-vm.nix and put-app-older-vm.nix begin the same way: its name, what it asks, and what
  # studio has more.
  name ? "put-app",
  asks ? ./put-app-vm.py,
  # Which app it is, and what it is made of.
  app ? ./memos-on-studio.py,
  images ? null,
  more ? {
    studio = { };
  },
}:
let
  inherit (pkgs) lib;
  tested = import ../platform/lib/tested-images.nix { inherit lib; } "linux-x64" (
    lib.importJSON ../tested/list.json
  );
  # One of the tested list, by its name there: the amd64 build, the test runs on
  # nothing else. Another version has another `hash`.
  image =
    pin: hash:
    let
      reference = tested.${pin};
      at = lib.splitString "@" reference;
      host = lib.head (lib.splitString "/" reference);
      tag = lib.removePrefix "${host}/" (lib.head at);
      name = lib.head (lib.splitString ":" tag);
      dir =
        pkgs.runCommand "image-${baseNameOf name}"
          {
            nativeBuildInputs = [ pkgs.skopeo ];
            SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
            outputHashMode = "recursive";
            outputHashAlgo = "sha256";
            outputHash = hash;
          }
          "skopeo copy --insecure-policy --preserve-digests --tmpdir $TMPDIR docker://${host}/${name}@${lib.last at} dir:$out";
    in
    {
      inherit reference dir;
      push = "skopeo copy --insecure-policy --preserve-digests --dest-tls-verify=false dir:${dir} docker://localhost:5000/${tag}";
    };
  memos = image "memos" "sha256-awCJbJhS9R8ugQzvdBWs/arDUf1BYOfEq5k5GW1LOkA=";
  database = image "memos-database" "sha256-S42d00/Gw9lHQk5g89Or6XuMB0O/lU+Ip3aIu6IfyPQ=";

  inherit (host) config;
  machines = import ./machines-vm.nix { inherit pkgs config agent; };
in
# The other test of an app with a database takes its image from here.
{
  inherit database;
}
// pkgs.testers.runNixOSTest {
  inherit name;
  skipTypeCheck = true;
  skipLint = true;
  nodes = {
    home = {
      imports = [
        machines.home
        machines.writes
      ];
      # A test asks it what the home committed.
      environment.systemPackages = [ pkgs.git ];
    };
    studio = {
      imports = [
        machines.computer
        more.studio
      ];
      services.dockerRegistry.enable = true;
      environment.systemPackages = [ pkgs.skopeo ];
      virtualisation.containers.registries.settings.registry =
        map
          (prefix: {
            inherit prefix;
            location = "localhost:5000";
            insecure = true;
          })
          [
            "docker.io"
            "ghcr.io"
          ];
      systemd.services.images-are-here = {
        wantedBy = [ "multi-user.target" ];
        after = [ "docker-registry.service" ];
        wants = [ "docker-registry.service" ];
        serviceConfig = {
          Type = "oneshot";
          RemainAfterExit = true;
          Restart = "on-failure";
          RestartSec = "1s";
          Environment = "HOME=/root";
          ExecStart = map (i: "${pkgs.skopeo}/bin/${i.push}") (
            if images != null then
              images image
            else
              [
                memos
                database
              ]
          );
        };
      };
    };
  };
  testScript =
    lib.concatStrings (
      lib.mapAttrsToList (k: v: "${k} = ${builtins.toJSON v}\n") {
        USER = config.fleet.operator.user;
        SITE = config.fleet.webApps.daedalus.hostname;
        REVISION = machines.revision;
        PORT = config.fleet.daedalus.controllerPort;
      }
    )
    + builtins.readFile ./home-and-studio.py
    + "\n\n"
    + builtins.readFile app
    + "\n\n"
    + builtins.readFile ./app-on-studio.py
    + "\n\n"
    + builtins.readFile asks;
}
