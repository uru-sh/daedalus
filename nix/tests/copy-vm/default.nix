# "A copy first" (agent/src/node/containers/copies.rs) with a real Postgres in
# the agent's own podman: versions of one small app that change its table so
# that the one before cannot read it. One of them does not start. The power
# goes and the agent is killed on the way, the disk is too full, and a person
# goes back. On ext4; and what needs no power cut also on a file system that
# copies at once, as a home on ZFS or btrfs has.
#
# Not a flake check (no VM builds in CI). Run it by hand:
# `nix build --no-link .#vmtest-copy -L`.
{
  pkgs,
  agent,
  # The image of a Postgres, as its makers publish it.
  database,
}:
let
  inherit (pkgs) lib;
  inherit
    (import ../machines-vm.nix {
      inherit pkgs agent;
      config = null;
    })
    computer
    ;
  base = pkgs.runCommand "base.tar" {
    nativeBuildInputs = [ pkgs.skopeo ];
  } "skopeo copy --insecure-policy --tmpdir $TMPDIR dir:${database.dir} docker-archive:$out:base:1";
  version =
    number:
    let
      image = pkgs.dockerTools.buildImage {
        name = "notes";
        tag = number;
        fromImage = base;
        copyToRoot = pkgs.runCommand "notes" { } ''
          install -D ${./notes.sh} $out/notes/run
          cp ${./sql}/* $out/notes/
          echo ${number} >$out/notes/version
        '';
        config = {
          Entrypoint = [ "/notes/run" ];
          Env = [ "PATH=/usr/local/bin:/usr/bin:/bin" ];
          User = "70:70";
        };
      };
      dir = pkgs.runCommand "notes-${number}" { nativeBuildInputs = [ pkgs.skopeo ]; } ''
        skopeo copy --insecure-policy --tmpdir "$TMPDIR" docker-archive:${image} dir:$out
        sha256sum $out/manifest.json | cut -d' ' -f1 | tr -d '\n' >$out/digest
      '';
    in
    {
      push = "skopeo copy --insecure-policy --preserve-digests --dest-tls-verify=false dir:${dir} docker://localhost:5000/notes:${number}";
      plan = pkgs.writeText "notes-${number}.json" (
        builtins.toJSON {
          version = 3;
          machine = "desk";
          homes.notes = 1;
          apps.notes = {
            name = "Notes";
            icon = "x";
            folders.rows = {
              kind = "state";
              owner = "notes";
              user = 70;
            };
            runs.database = {
              image = "example.org/notes:${number}@sha256:${builtins.readFile "${dir}/digest"}";
              environment = { };
              mounts = [
                {
                  folder = "rows";
                  target = "/data";
                }
              ];
              ready.port = 5432;
              stopSeconds = 60;
            };
            addresses = { };
          };
        }
      );
    };
  versions = lib.genAttrs [ "1" "2" "3" ] version;
  on = fsType: {
    imports = [ computer ];
    services.dockerRegistry.enable = true;
    environment.systemPackages = [ pkgs.skopeo ];
    virtualisation = {
      emptyDiskImages = [ 9216 ];
      fileSystems."/var/lib/uru-apps" = {
        device = "/dev/vdb";
        inherit fsType;
        autoFormat = true;
      };
      containers.registries.settings.registry = [
        {
          prefix = "example.org";
          location = "localhost:5000";
          insecure = true;
        }
      ];
    };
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
        ExecStart = lib.mapAttrsToList (_: v: "${pkgs.skopeo}/bin/${v.push}") versions;
      };
    };
  };
in
pkgs.testers.runNixOSTest {
  name = "copy";
  skipTypeCheck = true;
  skipLint = true;
  nodes = {
    atonce = on "xfs";
    slowly = on "ext4";
  };
  testScript =
    lib.concatStrings (lib.mapAttrsToList (n: v: "V${n} = ${builtins.toJSON v.plan}\n") versions)
    + builtins.readFile ./test.py;
}
