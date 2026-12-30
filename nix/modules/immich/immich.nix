# immich: photo backup and search. Four containers on immich-net (server,
# machine learning, postgres, redis), upstream's compose file for rootless
# podman. The server also joins traefik-net, for the UI and the two metrics
# ports. No port of the host is published. What bites is in AGENTS.md beside
# this file.
#
# What is different from upstream's compose file:
#   - machine learning uses the `-openvino` image, for the Intel GPU
#   - the server and machine learning get /dev/dri (video and OpenVINO)
#   - --userns=keep-id:uid=1000 maps the container's `node` to the operator
#   - the aliases `database` and `redis` keep the names the server expects
#   - IMMICH_TRUSTED_PROXIES names traefik's network
#
# Storage:
#   the folder `photos`          UPLOAD_LOCATION
#     upload/                    fresh uploads
#     library/<storageLabel>/    managed, template-organized
#     thumbs/, encoded-video/    can be made again
#     profile/, backups/         avatars and its own pg_dumps
#   the folders `database` and `model-cache`: on a fast disk

{
  config,
  appFolder,
  appRun,
  lib,
  mkRootlessContainer,
  mkDotenvSecret,
  ...
}:

let
  # The tag carries two versions that move by hand, never by the Update button:
  #  - the PostgreSQL MAJOR. A new major will not open the old data dir, so it is a dump/restore into a NEW directory:
  #    stop immich + ML, `pg_dump --clean --if-exists` from the old container,
  #    initdb the new major in a throwaway container on the new dir (same
  #    POSTGRES_USER/DB/INITDB_ARGS, TZ and env file; --network none), restore
  #    with psql --single-transaction ON_ERROR_STOP plus the search_path `sed`
  #    from docs.immich.app/administration/backup-and-restore, compare a
  #    row-count/schema fingerprint of both, then point the volume below at
  #    the new dir. The immich server must never start against the empty dir:
  #    it would migrate it and show the first-admin onboarding page.
  #  - the vchord version. Immich runs ALTER EXTENSION UPDATE and
  #    reindexes on its own when the image carries a newer one; never go
  #    backwards ("currently has … activated").
  immichPostgresImage =
    config.fleet.images.${config.fleet.moduleDefinitions.immich.components.immich-postgres.pin};
in
{
  options.fleet.modules.immich.enable = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "Immich photo backup and ML, with its own postgres.";
  };
  options.fleet.modules.immich.exposeRemotely = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "Publish it through the tunnel as well as on the LAN.";
  };
  config = lib.mkIf config.fleet.modules.immich.enable {
    fleet.daedalus.metricInputs."home.photos.storage" = "PHOTOS_STORAGE";

    # Its next tag is a PostgreSQL major or a vchord move, per the comment on
    # `immichPostgresImage`: a dump/restore or a reindex, never a pin edit.
    fleet.imageUpdates.immich-postgres.updatable = false;

    # Two halves of one release: they move in one commit.
    fleet.imageUpdates.immich.lockstep = [ "immich-machine-learning" ];

    # POSTGRES_PASSWORD + DB_PASSWORD (shared by db and server): sops-encrypted env.sops, decrypted to
    # /run/secrets/immich-env at activation. Edit with `sops env.sops`.
    sops.secrets."immich-env" = mkDotenvSecret (config.fleet.site.moduleVault + "/immich/env.sops");

    fleet.networkRuns = {
      immich-postgres.attachments = [ "immich:alias=database" ];
      immich-redis.attachments = [ "immich:alias=redis" ];
      immich-machine-learning.attachments = [ "immich" ];
      immich.attachments = [
        "immich"
        "traefik"
      ];
    };

    fleet.logStacks.immich = [
      "immich"
      "immich-postgres"
      "immich-redis"
      "immich-machine-learning"
    ];

    fleet.statePaths = {
      ${appFolder "immich" "model-cache"}.uid = 1000;
      # The PostgreSQL data dir. The next major (see the note on
      # immichPostgresImage) restores into an empty one. Since
      # 18 the image's entrypoint keeps the cluster in a subdir of it named
      # for the major (`19/`).
      ${appFolder "immich" "database"} = {
        uid = 999;
        mode = "0700";
      };
    };

    # One webApp: the UI (exposed remotely). The two telemetry ports (8081
    # api, 8082 microservices) are NOT published as web routes — prometheus
    # scrapes them directly by container DNS on traefik-net (see
    # prometheusScrapes below), so routing them through traefik + pi-hole +
    # gatus would be redundant surface for endpoints nobody browses by hand.
    fleet.webApps.immich = {
      serviceName = config.fleet.moduleDefinitions.immich.native.routes.immich.run;
      port = config.fleet.moduleDefinitions.immich.native.routes.immich.port;
      inherit (config.fleet.modules.immich) exposeRemotely;
    };

    # Bridge scrape — prometheus is on traefik-net too (see monitoring.nix).
    fleet.prometheusScrapes = [
      {
        job_name = "immich-api";
        static_configs = [ { targets = [ "immich:8081" ]; } ];
      }
      {
        job_name = "immich-microservices";
        static_configs = [ { targets = [ "immich:8082" ]; } ];
      }
    ];

    fleet.grafanaDashboardsByFolder."Services".immich = builtins.readFile ./assets/dashboard.json;

    virtualisation.oci-containers.containers.immich-postgres = mkRootlessContainer {
      image = immichPostgresImage;

      inherit ((appRun "immich" "immich-postgres")) volumes;

      environment = (appRun "immich" "immich-postgres").environment // {
        POSTGRES_USER = "immich";
        # Applied only on first initdb — can't be added later without
        # offline pg_checksums. Cheap insurance against bit-rot.
      };

      # POSTGRES_PASSWORD + DB_PASSWORD (same value, both keys consumed natively).
      environmentFiles = [ config.sops.secrets."immich-env".path ];

      extraOptions = [
        "--shm-size=128m"
      ];
    };

    virtualisation.oci-containers.containers.immich-redis = mkRootlessContainer {
      inherit ((appRun "immich" "immich-redis")) image;

    };

    virtualisation.oci-containers.containers.immich-machine-learning = mkRootlessContainer {
      inherit ((appRun "immich" "immich-machine-learning")) image;

      # The revised model set (3.3+, upstream's default "in a later release"):
      # fixes OpenVINO's occasional wrong outputs; no re-run of jobs needed.
      environment.MACHINE_LEARNING_MODEL_REVISION = "v2";

      # Keep the search model's TEXT half loaded so a search never waits on a
      # cold load. MODEL_TTL stays at its default (300s): an idle worker exits
      # and its replacement preloads only this, so the visual, OCR and face
      # models still leave memory between uploads (~1 GB resident, not ~7.6).
      # The name must match Admin › Machine Learning › Smart Search exactly —
      # any other spelling loads a second, unused copy (fixed upstream after
      # 3.3.6). Change both together.
      environment.MACHINE_LEARNING_PRELOAD__CLIP__TEXTUAL = "ViT-B-16-SigLIP2__webli";

      inherit ((appRun "immich" "immich-machine-learning")) volumes;

      extraOptions = [
        "--device=/dev/dri:/dev/dri"
      ];
    };

    virtualisation.oci-containers.containers.immich = mkRootlessContainer {
      inherit ((appRun "immich" "immich")) image;
      dependsOn = [
        "immich-postgres"
        "immich-redis"
        "immich-machine-learning"
      ];

      volumes = [
        "${appFolder "immich" "photos"}:/data"
        "/etc/localtime:/etc/localtime:ro"
      ];

      environment = (appRun "immich" "immich").environment // {
        # Match the bridge aliases above.
        DB_HOSTNAME = "database";
        DB_USERNAME = "immich";
        REDIS_HOSTNAME = "redis";

        # Honor X-Forwarded-For from traefik (correct IPs in audit logs).
        # Traefik dials immich over traefik-net, so the trusted peer is
        # that bridge's subnet (pinned in stacks/traefik).
        IMMICH_TRUSTED_PROXIES = config.fleet.bridgeSubnets.traefik;
        # /metrics on :8081 (api) + :8082 (microservices).
        # Bind explicitly to IPv4. Immich's default host is `::`, and from
        # v3.4.2 (@opentelemetry/exporter-prometheus 0.300.0) the metrics
        # server builds its base URL as `http://:::8081/` — invalid, so it
        # answers every scrape with 400 and both targets read up=0. The
        # bridges are IPv4-only, so 0.0.0.0 loses nothing for the API.
        IMMICH_HOST = "0.0.0.0";
      };

      # DB_PASSWORD — same env file as postgres so they stay in sync.
      environmentFiles = [ config.sops.secrets."immich-env".path ];

      extraOptions = [
        "--device=/dev/dri:/dev/dri" # iGPU for QSV transcoding
        "--userns=keep-id:uid=1000,gid=1000" # node (UID 1000) → the operator
      ];
    };
  };
}
