# registry — zot, the box's own OCI registry.
#
# Where the apps pipeline meets: the build agent (daedalus-build, stacks/daedalus)
# pushes every app image here as the `builder` user, and the deploy timers and containers
# pull anonymously via https://registry.<baseDomain>. What is kept and why, and what an
# operator must know, is in AGENTS.md: assets/config.json is JSON and carries no comments.
#
# Three doors:
#   - pushes: htpasswd basic auth. `builder` (machine-generated,
#     stacks/daedalus/builder.nix) is the only writer.
#   - pulls: anonymous, read only (accessControl anonymousPolicy), so deploy timers and
#     containers carry no credential. zot rejects anonymous DOCKER-CLI pulls by user agent
#     when auth is configured (zot PR #3868); podman is unaffected.
#   - the browser UI: native Pocket ID OIDC through the generic "oidc" provider, a
#     confidential client without PKCE (zot does PKCE for public clients only). Callback:
#     <externalUrl>/zot/auth/callback/oidc.
#
# The config is RENDERED at boot (mkSecretRender: the OIDC pair and a bcrypt htpasswd) to
# /run/registry/, NOT /run/zot: that is the container unit's RuntimeDirectory, which
# systemd wipes when the container stops.
#
# Retention runs inside zot's GC, so `gcInterval` is its cadence;
# `podman logs zot | grep -i retention` is where it reports.
#
# readTimeout/writeTimeout are raised from zot's 60s: a single blob PATCH slower than the
# timeout aborts the whole upload (zot #4079).
#
# The host brings:
#   fleet.modules.registry.enable       the switch (default off, as every catalog module)
#   site/vault/modules/registry/env.sops  REGISTRY_PROM_PASSWORD
#   fleet.images.zot                    the digest-pinned image (the full variant: ui,
#                                       search, metrics, scrub — `-minimal` has none)
# Requires the apps platform (asserted): the registry exists to feed it.

{
  config,
  lib,
  pkgs,
  mkRootlessContainer,
  mkDotenvSecret,
  mkSecretRender,
  pinnedImage,
  ...
}:

let
  inherit (config.fleet) offers;
  cfg = config.fleet.modules.registry;

  dataDir = "${config.fleet.stateRoot}/registry";

  # The box's image builder and its push identity (stacks/daedalus/builder.nix).
  inherit (config.fleet) builder;

  # The host's retirements as zot's FIRST retention policy (it applies the
  # first policy a repository matches — AGENTS.md explains the order), or
  # nothing. The trailing comma is the template's: its own policies follow.
  #
  # keepTags must name a pattern no tag can match, never be empty: zot deletes
  # a tag only when it matches none of the patterns, and an EMPTY keepTags
  # switches tag retention off for the repository altogether (v2.1.21,
  # `HasTagRetention` is `len(KeepTags) > 0`) — every tag is kept. An entry
  # with no patterns matches every tag, so the pattern is spelled out: a tag
  # is never the empty string.
  retirePolicy =
    if cfg.retireRepositories == [ ] then
      ""
    else
      builtins.toJSON {
        repositories = cfg.retireRepositories;
        deleteReferrers = true;
        deleteUntagged = true;
        keepTags = [ { patterns = [ "^$" ]; } ];
      }
      + ",";

  # The registry's admin is whoever signs in with the operator's e-mail. With
  # none stated there is no admin, rather than one with an empty name.
  noAdmin = config.fleet.operator.email == "";
  configTemplate = builtins.replaceStrings (
    [ "@RETIRE_POLICY@" ] ++ lib.optional noAdmin "\"\${OPERATOR_EMAIL}\""
  ) ([ retirePolicy ] ++ lib.optional noAdmin "") (builtins.readFile ./assets/config.json);
in
{
  options.fleet.modules.registry = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "zot, the box's own OCI registry.";
    };

    retireRepositories = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      example = [
        "old-app"
        "cache/old-app"
      ];
      description = ''
        Repositories to empty: every tag expires at the next retention pass
        and the following GC reclaims the blobs. For the images of apps that
        left the box — deleting their directories by hand would be wrong,
        because `dedupe` is on and a blob another repository shares may
        physically live under the one being removed; zot owns that
        bookkeeping. Remove an entry once its store is empty: this is a
        reclaim, not a rule.
      '';
    };

  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = config.fleet.modules.apps.enable;
        message = "fleet.modules.registry: the registry feeds the apps platform — enable fleet.modules.apps.";
      }
    ];

    sops.secrets."registry-env" = mkDotenvSecret (config.fleet.site.moduleVault + "/registry/env.sops");

    # traefik only, for the webApps serviceName route: everything that
    # pushes (the host's build agent) or pulls (the deploy oneshots, podman)
    # reaches zot through traefik.
    fleet.networkRuns.zot.attachments = [ "traefik" ];

    fleet.statePaths.${dataDir} = { };

    # zot PANICS if OIDC discovery fails at startup, and while it is down the
    # whole deploy loop stops: app-*-deploy can no longer pull from here.
    fleet.sso.discoveryConsumers = [ "zot" ];

    fleet.webApps.registry = {
      serviceName = "zot";
      port = 5000;
      # Anonymous read makes /v2/ answer 200 unauthenticated — gatus
      # probes the real registry API, not just the UI shell.
      healthPath = "/v2/";
    };

    fleet.logStacks.registry = [ "zot" ];
    fleet.daedalus.metricInputs."registry.images.metrics" = "REGISTRY_IMAGES";
    # zot_info's build and the release feed (the version and its gap).
    fleet.daedalus.metricInputs."registry.images.version" = "REGISTRY_VERSION";

    # zot prints its whole configuration at INFO on every start, and masks only
    # the secrets it knows to be secrets (the OIDC client secret). That line
    # would land in Loki, readable by anything with a Grafana session, so a
    # credential added to the config later must not reach it. Dropped; every
    # other line zot emits still arrives.
    fleet.logDrops.zot-config-dump = {
      selector = "{container=\"zot\"}";
      expression = "\"message\":\"configuration settings\"";
      reason = "zot_config_dump";
    };

    # Pocket ID client — id `zot`, secret generated on the box. Not
    # group-restricted: anonymous pull
    # is the point, and the browser UI is the only thing OIDC covers.
    # PKCE off — zot's generic oidc provider sends no verifier.
    fleet.ssoClients.zot = {
      displayName = "Zot";
      allowedGroups = [ ];
      callbackURLs = [ "https://${config.fleet.webApps.registry.hostname}/zot/auth/callback/oidc" ];
      pkce = false;
      # The creds feed the config render below, not the container's
      # environment — but listing the consumer is still what gates the
      # render on zot's unit and keeps the ordering honest.
      consumers = [ "zot" ];
      consumerEnv.id = "OIDC_CLIENT_ID";
    };

    # assets/config.json is a template in the readFile'd-body house
    # style: its ${VARS} expand in the render heredoc — OIDC_CLIENT_ID /
    # OIDC_CLIENT_SECRET from the declarative client's rendered env file,
    # the rest from env.sops, SSO_ISSUER injected here.
    #
    # This runs as root, and registry-env is the operator's (mkDotenvSecret), so
    # the env files are PARSED with grep, never sourced; every password reaches
    # htpasswd on stdin, never in argv (no hidepid here: /proc/*/cmdline is
    # world-readable). An empty prometheus value refuses the render — an empty
    # htpasswd password is an open door.
    #
    # The `builder` user (stacks/daedalus/builder.nix, while the GitHub App
    # exists) is the box's own image builder and the registry's only writer: its
    # password is machine-generated there and read here through its validating
    # reader. Its access policy (read/create/update, no delete) is in
    # assets/config.json unconditionally — a policy naming a user htpasswd lacks
    # grants nothing.
    systemd.services.registry-config-render = lib.mkMerge [
      (mkSecretRender {
        description = "Render zot config + htpasswd from registry-env";
        gates = [ "podman-zot.service" ];
        # Both renders gate on zot; only this edge orders them.
        after = [ "sso-zot-env-render.service" ];
        dir = "/run/registry";
        file = "/run/registry/config.json";
        prep = ''
          SSO_ISSUER=${lib.escapeShellArg config.fleet.sso.issuerUrl}
          REGISTRY_URL=${lib.escapeShellArg "https://${config.fleet.webApps.registry.hostname}"}
          # zot's adminPolicy matches the OIDC e-mail claim: the operator's IdP login.
          OPERATOR_EMAIL=${lib.escapeShellArg config.fleet.operator.email}
          # Plain unquoted KEY=value files: the first match, everything after `=`.
          env_get() { grep -m1 "^$2=" "$1" | cut -d= -f2-; }
          registry_env=${config.sops.secrets."registry-env".path}
          sso_env=${config.fleet.ssoClients.zot.envFile}
          REGISTRY_PROM_PASSWORD=$(env_get "$registry_env" REGISTRY_PROM_PASSWORD)
          OIDC_CLIENT_ID=$(env_get "$sso_env" OIDC_CLIENT_ID)
          OIDC_CLIENT_SECRET=$(env_get "$sso_env" OIDC_CLIENT_SECRET)
          for v in REGISTRY_PROM_PASSWORD; do
            if [ -z "''${!v}" ]; then
              echo "registry-config-render: $v is empty in registry-env; refusing to render htpasswd" >&2
              exit 1
            fi
          done
          ${lib.optionalString builder.enable ''
            # The builder user enters htpasswd only with a password its reader
            # accepts (root 0600, exactly 64 hex): an empty one would let anyone
            # push. A refusal keeps zot up for everyone else and fails the builder
            # closed; daedalus-build-dockerconfig is the unit that fails loudly.
            if ! BUILDER_PASSWORD=$(${builder.registryPasswordRead}); then
              BUILDER_PASSWORD=
              echo "registry-config-render: builder password refused; htpasswd rendered WITHOUT the builder user" >&2
            fi
          ''}
          {
            printf '%s' "$REGISTRY_PROM_PASSWORD" | ${pkgs.apacheHttpd}/bin/htpasswd -niB prometheus
            ${lib.optionalString builder.enable ''
              if [ -n "$BUILDER_PASSWORD" ]; then
                printf '%s' "$BUILDER_PASSWORD" | ${pkgs.apacheHttpd}/bin/htpasswd -niB ${builder.registryUser}
              fi
            ''}
          } | install -m 0400 -o ${config.fleet.appsUser.user} -g ${config.fleet.appsUser.group} /dev/stdin /run/registry/htpasswd
        '';
        content = configTemplate;
      })
      {
        # A render that changes on a rebuild is RESTARTED rather than stopped and
        # started, so the PartOf below carries the restart to zot in the same job:
        # zot bind-mounts the rendered files, and `install` replaces them with new
        # inodes that a running container never sees. Stop-then-start would take
        # zot down with the render in the stop phase and leave it down until
        # switch-to-configuration starts the active targets again at the very end.
        stopIfChanged = false;
      }
      (lib.mkIf builder.enable {
        after = [ "daedalus-build-registry-password.service" ];
        wants = [ "daedalus-build-registry-password.service" ];
        # Rotating the builder password (builder.nix header) re-renders this.
        partOf = [ "daedalus-build-registry-password.service" ];
      })
    ];

    # Every restart of the render reaches the container that reads its output.
    systemd.services.podman-zot.partOf = [ "registry-config-render.service" ];

    # /metrics requires auth once auth is configured (zot >= 2.1.18), so
    # the plain webApps scrape can't be used. Own render dir — the
    # prometheus container must not see /run/registry (htpasswd + OIDC
    # secret live there).
    systemd.services.registry-prom-password = mkSecretRender {
      description = "Render zot scrape password for prometheus";
      gates = lib.optional (offers ? monitoring) "podman-${offers.monitoring.run}.service";
      dir = "/run/registry-prom";
      file = "/run/registry-prom/password";
      # Parsed, not sourced: registry-env is the operator's, this runs as root.
      prep = ''
        REGISTRY_PROM_PASSWORD=$(grep -m1 '^REGISTRY_PROM_PASSWORD=' ${
          config.sops.secrets."registry-env".path
        } | cut -d= -f2-)
        if [ -z "$REGISTRY_PROM_PASSWORD" ]; then
          echo "registry-prom-password: REGISTRY_PROM_PASSWORD is empty in registry-env" >&2
          exit 1
        fi
      '';
      content = "\${REGISTRY_PROM_PASSWORD}";
    };

    # Without monitoring there is nothing to mount it in.
    virtualisation.oci-containers.containers.${offers.monitoring.run or null}.volumes = [
      "/run/registry-prom:/run/secrets/registry-prom:ro"
    ];

    # What this stack hands the control plane: the registry's name, for the
    # site identity and the pages' image links.
    fleet.dashboard.registry.env.REGISTRY_HOST = config.fleet.webApps.registry.hostname;
    # Prometheus on traefik-net scrapes zot by container DNS, as the
    # htpasswd `prometheus` user (any authenticated identity may read
    # /metrics).
    fleet.prometheusScrapes = [
      {
        job_name = "registry";
        basic_auth = {
          username = "prometheus";
          password_file = "/run/secrets/registry-prom/password";
        };
        static_configs = [ { targets = [ "zot:5000" ]; } ];
      }
    ];

    virtualisation.oci-containers.containers.zot = mkRootlessContainer {
      image = pinnedImage "zot" "ghcr.io/project-zot/zot";
      volumes = [
        "/run/registry/config.json:/etc/zot/config.json:ro"
        "/run/registry/htpasswd:/etc/zot/htpasswd:ro"
        "${dataDir}:/var/lib/zot"
      ];
    };
  };
}
