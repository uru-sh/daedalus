# Docker Hub pulls by DIGEST go to Google's Hub cache first. Anonymous Hub pulls
# are capped (about 100 manifest GETs in 6 h per address), and an update of every
# app used them up in the middle of a rebuild. Every pull a rebuild makes is by
# digest, and a digest is content-addressed, so the mirror cannot hand back
# anything else. A miss falls through to docker.io. `digest-only` keeps TAG
# lookups (which version is newest) on docker.io, so a lagging cache never picks
# a pin.
{ config, lib, ... }:
{
  options.fleet.dockerHubMirror.enable = lib.mkEnableOption "Google's cache of Docker Hub for pulls by digest";

  config = lib.mkIf config.fleet.dockerHubMirror.enable {
    environment.etc."containers/registries.conf.d/50-docker-hub-mirror.conf".text = ''
      [[registry]]
      prefix = "docker.io"
      location = "docker.io"

      [[registry.mirror]]
      location = "mirror.gcr.io"
      pull-from-mirror = "digest-only"
    '';
  };
}
