# The installer on real clean systems: the images Ubuntu and Debian publish,
# each checked by the fingerprint its maker publishes beside it, as a person's
# new computer beside a home. agent/e2e-install.sh builds what is installed
# and runs this; it is a script and no `nix build`, because a clean system
# fetches its packages, an app's images and a model as a person's does.
{
  pkgs,
  host,
  agent,
}:
let
  inherit (pkgs) lib;
  inherit (host) config;
  machines = import ../machines-vm.nix { inherit pkgs config agent; };
  ubuntu = "https://cloud-images.ubuntu.com/releases";
  debian = "https://cloud.debian.org/images/cloud";
  images = {
    "ubuntu-24.04" = {
      url = "${ubuntu}/24.04/release-20261213/ubuntu-24.04-server-cloudimg-amd64.img";
      sha256 = "ce8aacfc51dca2628edf87901336f21d0443bb9961d8523e727f33d76c2c77e2";
    };
    "ubuntu-26.04" = {
      url = "${ubuntu}/26.04/release-20261212/ubuntu-26.04-server-cloudimg-amd64.img";
      sha256 = "3deac6366b7ab3a2f0c60e96292362ec707ea245c8a5d3cbdff02f5afaa6f1c0";
    };
    "debian-13" = {
      url = "${debian}/trixie/20261217-2695/debian-13-genericcloud-amd64-20261217-2695.qcow2";
      sha512 = "95353a3ba8480eb3560ccbb6cff82738d9d0fb066cc30fff9ce8d6978468f8cb82d5b935b8f150d3f481f33dba62be6b2236e7a79111e33569762269867a2e42";
    };
    # Too old for Daedalus.
    "debian-12" = {
      url = "${debian}/bookworm/20261217-2695/debian-12-genericcloud-amd64-20261217-2695.qcow2";
      sha512 = "13fdbdd402156a8ba32e985c5fdf25288d6be4e0adb24a99ae3201335d0ccc960cdb484dcb9378ed7706cf56f3294bba74a4e81e2def278f3e7881abbd16d368";
    };
  };
  # What the maker of a cloud says to a new computer: its name, Ana, its two
  # networks and the test's way in.
  # The project's own servers are no part of a test: nothing here finds them.
  names = lib.importJSON ../../../agent/names/names.json;
  nowhere = lib.concatMapStringsSep " " (n: names.${n}) [
    "site"
    "meet"
    "meeting"
  ];
  seed = pkgs.runCommand "seed.iso" { nativeBuildInputs = [ pkgs.cdrkit ]; } ''
    mkdir seed
    substitute ${./user-data} seed/user-data --replace-fail @nowhere@ '${nowhere}'
    cp ${./network-config} seed/network-config
    printf 'instance-id: studio\nlocal-hostname: studio\n' >seed/meta-data
    genisoimage -quiet -J -r -V cidata -o $out seed
  '';
  removal = ../remove-vm/list.sh;
  tested = import ../../platform/lib/tested-images.nix { inherit lib; } "linux-x64" (
    lib.importJSON ../../tested/list.json
  );
in
(pkgs.testers.runNixOSTest {
  name = "install";
  skipTypeCheck = true;
  skipLint = true;
  # The new computers are no NixOS: the script starts them itself.
  nodes.home = {
    imports = [ machines.home ];
    # It speaks with the computers of the test and nobody else.
    virtualisation.restrictNetwork = true;
    # Settings of its own, for the script to give a name to a model.
    environment.etc."nixos/site".source = lib.mkForce "/var/lib/test-site";
    environment.systemPackages = [ pkgs.python3 ];
    users.users.reader = {
      isSystemUser = true;
      group = "nogroup";
      uid = 990;
    };
    systemd.tmpfiles.rules = [
      "C+ /var/lib/test-site 0755 ${config.fleet.operator.user} users - ${../../../example-host/site}"
      "Z /var/lib/test-site u+w - - -"
      "d /run/test-home 0777 root root -"
      "d /run/test-models 0710 ${config.fleet.operator.user} nogroup -"
    ];
    systemd.services = {
      # In place of the program that asks the makers for their releases.
      reader = {
        wantedBy = [ "multi-user.target" ];
        serviceConfig = {
          User = "reader";
          ExecStart = "${lib.getExe pkgs.python3} ${./reader.py} /run/test-home/feed.sock";
        };
      };
      daedalus-controller.serviceConfig = {
        ReadWritePaths = [
          "/run/test-home"
          "/run/test-models"
        ];
        EnvironmentFile = pkgs.writeText "home.env" ''
          DAEDALUS_FEED_SOCKET=/run/test-home/feed.sock
          DAEDALUS_FEEDS_UID=990
          DAEDALUS_MODELS_SOCKET=/run/test-models/models.sock
          DAEDALUS_MODELS_URL=http://models.test
          DAEDALUS_MODELS_UID=990
        '';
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
        KEYS = "${config.fleet.machineState}/controller";
        QEMU = "${pkgs.qemu_test}/bin";
        IMAGES = lib.mapAttrs (_: i: "${pkgs.fetchurl i}") images;
        NOWHERE = lib.splitString " " nowhere;
        SEED = "${seed}";
        PLAN = lib.replaceStrings [ "@memos@" "@memos-database@" ] [ tested.memos tested.memos-database ] (
          builtins.readFile ./plan.json
        );
        # The list the test of the removal compares; it is that test's.
        LIST = if builtins.pathExists removal then builtins.readFile removal else "";
      }
    )
    + builtins.readFile ./test.py;
}).driver
