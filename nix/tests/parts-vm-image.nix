# The programs of the app in parts-vm.nix, each named by its first argument,
# as two images: one starts an init process itself. `digest` is what a
# registry calls it.
{ pkgs }:
let
  inherit (pkgs) lib;
  registry = pkgs.writeText "registry.yml" ''
    version: 0.1
    storage:
      filesystem:
        rootdirectory: /run/test/registry
    http:
      addr: 127.0.0.1:5000
  '';
  part = pkgs.writeTextFile {
    name = "part";
    destination = "/bin/part";
    executable = true;
    text = builtins.readFile ./parts-vm-part.sh;
  };
  make =
    name: config:
    let
      image = pkgs.dockerTools.buildImage {
        inherit name config;
        tag = "latest";
        copyToRoot = [
          pkgs.busybox
          pkgs.tini
          part
        ];
      };
      dir = pkgs.runCommand "${name}-dir" { nativeBuildInputs = [ pkgs.skopeo ]; } ''
        skopeo copy --insecure-policy --tmpdir "$TMPDIR" docker-archive:${image} dir:$out
        sha256sum $out/manifest.json | cut -d' ' -f1 | tr -d '\n' >$out/digest
      '';
    in
    {
      inherit dir;
      reference = "example.org/${name}:1@sha256:${builtins.readFile "${dir}/digest"}";
      push = "skopeo copy --insecure-policy --preserve-digests --dest-tls-verify=false dir:${dir} docker://localhost:5000/${name}:1";
    };
  plain = make "part" { Entrypoint = [ "part" ]; };
  own = make "part-own-init" {
    Entrypoint = [
      "/bin/tini"
      "--"
      "part"
    ];
  };
in
{
  inherit plain own;
  # For a computer that is no NixOS, in the words of its script: the registry it
  # starts, and what puts both images in it.
  beside = {
    REGISTRY = "${lib.getExe' pkgs.distribution "registry"} serve ${registry}";
    PUSH = lib.concatMapStringsSep " && " (i: "${pkgs.skopeo}/bin/${i.push}") [
      plain
      own
    ];
    CURL = lib.getExe pkgs.curl;
  };
  # On a machine with a registry of its own that is called example.org.
  machine = {
    services.dockerRegistry.enable = true;
    environment.systemPackages = [
      pkgs.skopeo
      pkgs.buildah
    ];
    virtualisation = {
      memorySize = 3072;
      diskSize = 6144;
      cores = 2;
      podman.enable = true;
      containers.registries.settings.registry = [
        {
          prefix = "example.org";
          location = "localhost:5000";
          insecure = true;
        }
        {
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
        ExecStart = map (i: "${pkgs.skopeo}/bin/${i.push}") [
          plain
          own
        ];
      };
    };
  };
}
