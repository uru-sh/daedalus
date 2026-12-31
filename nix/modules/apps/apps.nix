# apps — the platform for the box's own self-built apps.
#
# Each entry in `fleet.apps` (declared in platform/apps-options.nix, whose options say what
# each switch does) materializes:
#   - a container `app-<name>` listening on port 3000. On `traefik-net`, and on the
#     shared database's and store's bridges when it uses them;
#   - a webApp at `<name>.<baseDomain>`; `stage = "live"` also publishes it;
#   - with `postgres.enable`, a role and database `<name>` (modules/app-db); with
#     `objectStorage.enable`, a bucket and its key (modules/garage);
#   - with `auth.mode`, a client at the identity provider (modules/pocket-id/clients.nix):
#     "proxy" gates the router and the app never knows, "native" hands the app its OIDC_*;
#   - with `prometheus.enable`, a scrape and the app's dashboard;
#   - the deploy timer and unit (assets/deploy.sh), and one timer per scheduled task.
#
# The key is used as it is for the container, the role, the database, the vault file and
# the repository under the site's GitHub owner. Port and storage are not options: we build
# the images, so the rules are ours. What an operator must know is in AGENTS.md.
#
# Where a container's environment comes from:
#
#   environmentFiles = [
#     <machineState>/apps/<name>/env    # always: AUTH_SECRET, minted at first boot
#     <machineState>/app-db/<name>/env  # postgres (DATABASE_URL, POSTGRES_*)
#     <machineState>/garage/<name>/env  # objectStorage (S3_*)
#     /run/app-<name>-smtp/env          # mail (SMTP_PASSWORD)
#     <the app's own>                   # .environmentFiles
#   ];
#   environment = {
#     APP_NAME, APP_HOSTNAME, APP_PUBLIC_URL, PORT     # always
#     LITELLM_BASE_URL                                 # litellm
#     SMTP_HOST, SMTP_PORT, SMTP_USER, MAIL_TO         # mail
#     <the app's own>                                  # .env
#   };
#
# The host brings:
#   fleet.modules.apps.enable   the switch (platform/apps-options.nix; default off)
#   site/apps.json              the registry, exported by the control plane's Apply
#   site/vault/apps/<n>-env.sops   an app's operator secrets, when it has any
# Requires the reverse proxy, the shared cluster (for postgres apps), the
# identity provider (for gated apps) and the registry (for the deploy loop).

{
  config,
  lib,
  pkgs,

  mkRootlessContainer,
  mkSecretRender,
  ...
}:

let
  cfg = config.fleet.apps;

  # The outer config's identity facts, bound here because the fleet.apps
  # submodule below shadows `config` with its own.
  inherit (config.fleet) appsUser;

  appSecretsBase = "${config.fleet.machineState}/apps";
  appDbEnvBase = "${config.fleet.machineState}/app-db";
  # The bucket bootstrap's env files (modules/garage) — the same path that
  # module writes, derived here the way appDbEnvBase is, so no fragment reads
  # `fleet.appBuckets` while that option is still being assembled from them.
  appBucketEnvBase = "${config.fleet.machineState}/garage";

  # Last deploy result per app, `<digest> ok|failed`; a sibling
  # `<name>.pull` marker file means pulls are currently failing (the two
  # axes are independent — see deploy.sh). systemd owns the dir
  # (StateDirectory below); the state file is what keeps a failed deploy
  # loud across subsequent no-op ticks.
  deployStateDir = "/var/lib/app-deploy";

  # The deploy health-check dials traefik at the LAN IP directly rather
  # than trusting DNS, so a pi-hole hiccup can't read as a dead app.
  inherit (config.fleet) lanIp;

  # One DNS label, then the base domain. Dots in the domain are escaped so
  # they cannot act as the regex any-char and quietly admit "exampleXorg".
  hostnameRe = "[a-z0-9]([a-z0-9-]*[a-z0-9])?\\.${
    lib.replaceStrings [ "." ] [ "\\." ] config.fleet.baseDomain
  }";

  # ── one app, in pieces ──────────────────────────────────────────────────
  #
  # `mkApp` is what one `fleet.apps.<name>` entry materializes into. It is
  # assembled from named pieces, each a function of the same context (the
  # facts derived once from the entry, below) returning the option paths it
  # owns. Every path comes from exactly one piece — a list-typed one split
  # across two would concatenate in whatever order the merge happened to
  # take — and the pieces are joined with `lib.recursiveUpdate`, never `//`,
  # which would let a later piece's `fleet` replace an earlier one's whole.

  # The facts every piece reads, derived once per app.
  mkAppCtx =
    name: app:
    let
      cName = "app-${name}";
      # `<name>.<baseDomain>` unless the app names its own. Overriding is a
      # pure rename of the published address: the container, the database, the
      # sops file and the repo all stay keyed by `name`.
      hostname = if app.hostname != null then app.hostname else "${name}.${config.fleet.baseDomain}";
      publicUrl = "https://${hostname}";

      # Baseline (always-on) per-app secrets file.
      appSecretsFile = "${appSecretsBase}/${name}/env";

      postgresEnabled = app.postgres.enable;
      appDbEnvFile = "${appDbEnvBase}/${name}/env";

      objectStorageEnabled = app.objectStorage.enable;
      bucketEnvFile = "${appBucketEnvBase}/${name}/env";

      # The relay password, rendered for this container alone (tmpfs).
      mailEnabled = app.mail.enable;
      mailEnvDir = "/run/${cName}-smtp";
      mailEnvFile = "${mailEnvDir}/env";

      # Every app here runs: an entry still waiting for its first image never
      # becomes a `fleet.apps` value at all (declarations.nix).
      #
      # `stage = "off"` means no ingress: no webApp, so no traefik router, no
      # DNS, no gatus probe, no Cloudflare route. The container still runs —
      # an app that only ever talks to the database is off, not gone.
      exposed = app.stage != "off";

      # cgroup v2 caps — see the `resources` option descriptions for what each
      # one actually enforces. Each flag is omitted entirely when null.
      #
      # `--memory-swap` is pinned to `--memory` deliberately: podman writes it
      # into memory.swap.max verbatim and defaults it to 2× memory when unset,
      # so NOT passing it triples the effective ceiling.
      resourceFlags =
        lib.optional (app.resources.cpus != null) "--cpus=${toString app.resources.cpus}"
        ++ lib.optionals (app.resources.memoryMb != null) [
          "--memory=${toString app.resources.memoryMb}m"
          "--memory-swap=${toString app.resources.memoryMb}m"
        ]
        ++ lib.optional (app.resources.pids != null) "--pids-limit=${toString app.resources.pids}";

      # VPN egress: borrow a gluetun container's netns for ALL traffic
      # instead of joining traefik-net (a gluetun instance the host runs). The
      # requirements for private storage, metrics and ingress are
      # enforced via `assertions` below.
      egressEnabled = app.egress.container != null;
      # Where it asks the models, if it does.
      gateway = if app.litellm.enable then config.fleet.litellmBaseUrl else null;

      # ── scheduled tasks ───────────────────────────────────────────────────
      #
      # One `app-<name>-task-<id>` .service + .timer per entry, each a
      # `podman exec` into this app's own container. `User = <operator>` +
      # XDG_RUNTIME_DIR is what makes rootless podman work from a system
      # unit (the shape the host's nextcloud-cron uses). A task restarts nothing, so unlike the deploy unit
      # it needs no root and no setpriv.
      taskUnits = app.tasks;
      taskUnitName = t: "${cName}-task-${t.id}";

      # argv → one ExecStart line. `escapeShellArgs` gives systemd's own
      # parser single-quoted words, so nothing in a command value can split
      # into a second argument; `%` is doubled because systemd expands
      # specifiers before it splits the line, and a literal `%` in a command
      # would otherwise become something else entirely.
      taskExecStart =
        t:
        lib.replaceStrings [ "%" ] [ "%%" ] (
          lib.escapeShellArgs (
            [
              "${pkgs.podman}/bin/podman"
              "exec"
              cName
            ]
            ++ t.command
          )
        );

      # SSO. "proxy" = traefik forward-auth in front of the router;
      # "native" = the app is the OIDC client. Both declare the Pocket
      # ID client itself via fleet.ssoClients.
      proxyAuth = app.auth.mode == "proxy";
      nativeAuth = app.auth.mode == "native";
      # Isolation only makes sense for a bridge-routed app with SSO of either
      # shape (see the option's description); egress apps aren't on a bridge.
      isolatedAuth = (proxyAuth || nativeAuth) && app.auth.isolated;
      # Where the IdP sends the browser back. The forward-auth plugin
      # owns /oidc/callback on the app's own hostname; a native app
      # mounts its framework's callback path — Auth.js's shape for the
      # provider id `pocket-id`, which every native app registers under.
      oidcCallback =
        if proxyAuth then "${publicUrl}/oidc/callback" else "${publicUrl}/api/auth/callback/pocket-id";

      displayName = lib.toSentenceCase name;

      # Pull-and-redeploy. House style (cf. cloudflared-route-sync): nix
      # injects the parameters, the bash body lives in a standalone
      # shellcheckable assets/*.sh. setpriv/env/podman are absolute because
      # the privilege-dropped child doesn't inherit this PATH — see the
      # header of deploy.sh.
      deployScript = pkgs.writeShellApplication {
        name = "app-${name}-deploy";
        runtimeInputs = [
          pkgs.curl
          pkgs.systemd
          pkgs.coreutils
          pkgs.msmtp # send_alert in deploy.sh (transition emails)
        ];
        text = ''
          APP=${lib.escapeShellArg name}
          IMAGE=${lib.escapeShellArg app.image}
          UNIT=${lib.escapeShellArg "podman-${cName}.service"}
          APP_HOST=${lib.escapeShellArg hostname}
          HEALTH_PATH=${
            lib.escapeShellArg (
              # A gated app answers 302-to-the-IdP on "/", which passes
              # (< 500) while certifying the middleware rather than the
              # new image. The auth bypass path is the one URL that
              # still reaches the real upstream, so default to it.
              if app.auth.healthPath != null then app.auth.healthPath else "/"
            )
          }
          HEALTH_TIMEOUT=90
          # The health check dials the app THROUGH traefik, so `stage = "off"`
          # leaves nothing to dial and every deploy would report failure.
          EXPOSED=${if exposed then "1" else "0"}
          LAN_IP=${lib.escapeShellArg lanIp}
          STATE=${lib.escapeShellArg "${deployStateDir}/${name}"}
          # The published record daedalus decodes — see publish_state in the
          # script body. Same directory, so it rides the existing :ro mount.
          STATE_JSON=${lib.escapeShellArg "${deployStateDir}/${name}.json"}
          SETPRIV=${pkgs.util-linux}/bin/setpriv
          ENV_BIN=${pkgs.coreutils}/bin/env
          PODMAN=${pkgs.podman}/bin/podman
          OPERATOR_USER=${lib.escapeShellArg config.fleet.appsUser.user}
          OPERATOR_GROUP=${lib.escapeShellArg config.fleet.appsUser.group}
          OPERATOR_HOME=${lib.escapeShellArg config.fleet.appsUser.home}
          OPERATOR_RUNTIME_DIR=${lib.escapeShellArg config.fleet.appsUser.runtimeDir}
          # Names the box in the alert subjects.
          HOSTNAME=${lib.escapeShellArg config.networking.hostName}
          # Deploy-failure alert relay (platform/mail's msmtp).
          NOTIFY_FROM=${lib.escapeShellArg config.fleet.mail.sender}
          NOTIFY_TO=${lib.escapeShellArg config.fleet.mail.alertTo}

          ${builtins.readFile ./assets/deploy.sh}
        '';
      };
    in
    {
      inherit
        name
        app
        gateway
        cName
        hostname
        publicUrl
        appSecretsFile
        postgresEnabled
        appDbEnvFile
        objectStorageEnabled
        bucketEnvFile
        mailEnabled
        mailEnvDir
        mailEnvFile
        exposed
        resourceFlags
        egressEnabled
        taskUnits
        taskUnitName
        taskExecStart
        proxyAuth
        nativeAuth
        isolatedAuth
        oidcCallback
        displayName
        deployScript
        ;
    };

  # What an entry must satisfy — the combinations the options allow but the
  # platform cannot honour, and the task fields that become unit names.
  appAssertions =
    {
      name,
      app,
      egressEnabled,
      postgresEnabled,
      objectStorageEnabled,
      proxyAuth,
      nativeAuth,
      exposed,
      ...
    }:
    {
      assertions = [
        {
          assertion =
            egressEnabled && postgresEnabled
            -> (config.fleet.vpnEgress.${app.egress.container}.databaseLink or false);
          message = "fleet.apps.${name}: the selected exit must supply a private database link.";
        }
        {
          assertion =
            egressEnabled && objectStorageEnabled
            -> (config.fleet.vpnEgress.${app.egress.container}.bucketLink or false);
          message = "fleet.apps.${name}: the selected exit must supply a private bucket link.";
        }
        {
          assertion = objectStorageEnabled -> config.fleet.modules.garage.enable;
          message = "fleet.apps.${name}: `objectStorage.enable` needs the object store — enable fleet.modules.garage.";
        }
        {
          assertion =
            egressEnabled && app.egress.hostPort != null
            -> app.egress.hostPort == config.fleet.allocations.hostPort "app-${name}" "tcp" app.egress.hostPort;
          message = "fleet.apps.${name}: egress.hostPort must match the network reservation for app-${name}.";
        }
        {
          assertion =
            egressEnabled
            -> (config.fleet.networkPlan."app-${name}".outbound.exit or null) == app.egress.container;
          message = "fleet.apps.${name}: egress must select a registered VPN owner.";
        }
        {
          assertion =
            egressEnabled
            -> (
              if config.fleet.vpnEgress.${app.egress.container}.bridged or false then
                !exposed || builtins.elem 3000 config.fleet.vpnEgress.${app.egress.container}.proxyPorts
              else
                app.egress.hostPort != null
                && (
                  !exposed
                  || builtins.elem "${toString app.egress.hostPort}:3000" (
                    config.fleet.networkPlan.${app.egress.container}.publishedPorts or [ ]
                  )
                )
            );
          message = "fleet.apps.${name}: the selected exit must route the app listener via a private proxy link or matching legacy publication.";
        }
        {
          assertion = !(egressEnabled && app.prometheus.enable);
          message = "fleet.apps.${name}: `egress` cannot combine with `prometheus.enable` — a netns'd app isn't reachable from monitoring-net, so the scrape target would be permanently down.";
        }
        {
          assertion = app.auth.isolated -> ((proxyAuth || nativeAuth) && !egressEnabled);
          message = "fleet.apps.${name}: `auth.isolated` needs `auth.mode` to be \"proxy\" or \"native\", and no `egress` — isolation puts the container on a private bridge whose only other member is traefik, which a netns'd app can't join and a native-OIDC app gains nothing from.";
        }
        {
          assertion = !(app.auth.isolated && app.prometheus.enable);
          message = "fleet.apps.${name}: `auth.isolated` cannot combine with `prometheus.enable` — prometheus dials the app over traefik-net, which isolation removes.";
        }
        {
          assertion = app.auth.headers != { } -> proxyAuth;
          message = "fleet.apps.${name}: `auth.headers` are set by the forward-auth middleware — they only exist under `auth.mode = \"proxy\"`.";
        }
        {
          assertion = proxyAuth -> exposed;
          message = "fleet.apps.${name}: `auth.mode = \"proxy\"` needs an ingress to gate — the forward-auth middleware is generated from the webApp, and `stage = \"off\"` emits none. Use `auth.mode = \"none\"` while it is unexposed, or expose it.";
        }
        {
          assertion = app.prometheus.enable -> exposed;
          message = "fleet.apps.${name}: `prometheus.enable` with `stage = \"off\"` would be a permanently-down scrape target — an unexposed app leaves traefik-net, so prometheus cannot reach it.";
        }
        {
          # Rejected at eval rather than left to fail at runtime, because the
          # runtime failure is a TLS error in the browser with a valid-looking
          # config behind it — the router works, the DNS works, and only the
          # cert is wrong.
          assertion = app.hostname == null || builtins.match hostnameRe app.hostname != null;
          message = "fleet.apps.${name}: hostname \"${toString app.hostname}\" must be exactly one label under ${config.fleet.baseDomain} (e.g. \"chat.${config.fleet.baseDomain}\"). traefik serves a single wildcard cert, `sans=*.${config.fleet.baseDomain}`, which matches one label only — a deeper name would get the wrong certificate, and the CF tunnel and pi-hole make the same assumption. A second apex needs its own cert, tunnel config and DNS.";
        }
        {
          assertion = lib.all (h: builtins.match hostnameRe h != null) app.hostnameAliases;
          message = "fleet.apps.${name}: every hostnameAliases entry must be exactly one label under ${config.fleet.baseDomain}, for the same wildcard-certificate reason as hostname.";
        }
        {
          # Not tidiness: a duplicate id would define ONE unit twice, and the
          # module system would merge two different commands into a single
          # `app-<name>-task-<id>` whose ExecStart is whichever definition won.
          # The operator would see one task in daedalus and another on the box.
          assertion = lib.length (lib.unique (map (t: t.id) app.tasks)) == lib.length app.tasks;
          message = "fleet.apps.${name}: two tasks share an id (${
            lib.concatStringsSep ", " (map (t: t.id) app.tasks)
          }) — task ids must be unique within an app, because each one becomes exactly one systemd unit named app-${name}-task-<id>.";
        }
      ]
      ++ lib.concatMap (t: [
        {
          # SECURITY CONTROL, not validation for its own sake: this string is
          # interpolated into a systemd unit name, and the root helper's
          # `task-run` verb (stacks/daedalus) hands that name to a root
          # `systemctl start`. Anything outside [a-z0-9-] — a slash, a dot, a
          # space, `../` — is an attempt to name a unit other than this task's.
          # The charset is checked here so a bad id can never reach a unit
          # name at all, in addition to the verb's value list.
          assertion = builtins.match "[a-z0-9][a-z0-9-]{0,39}" t.id != null;
          message = "fleet.apps.${name}: task id \"${t.id}\" is not allowed — it must match ^[a-z0-9][a-z0-9-]{0,39}$ (lowercase letters, digits and dashes, starting with a letter or digit, at most 40 characters). The id becomes part of the systemd unit name app-${name}-task-${t.id}, which root starts, so the charset is a security boundary. Rename the task in daedalus.";
        }
        {
          assertion = t.command != [ ];
          message = "fleet.apps.${name}: task \"${t.id}\" has an empty `command` — give it the argv to run inside the container, e.g. [ \"node\" \"scripts/digest.mjs\" ]. An empty command would generate a unit that execs nothing and fails on every tick.";
        }
        {
          assertion = t.timeoutSec > 0;
          message = "fleet.apps.${name}: task \"${t.id}\" has timeoutSec = ${toString t.timeoutSec} — it must be a positive number of seconds (the default is 900). It becomes TimeoutStartSec on the generated unit, where 0 means \"no timeout at all\" and a hung run would hold the unit active forever.";
        }
        {
          # The contract puts schedule expansion in the app, not here (nix
          # stays dumb: JSON in, system out). systemd's shorthands would be
          # ACCEPTED by the timer, which is exactly the problem — `hourly` and
          # `daily` both fire at :00, where the hourly speed test saturates the
          # uplink and takes house-wide DNS with it for a minute or two. A job
          # landing there fails to resolve and can still report success.
          assertion =
            !(lib.elem t.schedule [
              "minutely"
              "hourly"
              "daily"
              "monthly"
              "weekly"
              "yearly"
              "annually"
              "quarterly"
              "semiannually"
            ]);
          message = "fleet.apps.${name}: task \"${t.id}\" uses the systemd shorthand schedule \"${t.schedule}\", which fires on the hour. Write a concrete OnCalendar with a minute that is not :00 (e.g. \"*-*-* 04:23:00\") — daedalus expands its hourly/daily presets to one before writing apps.json, for exactly this reason.";
        }
      ]) app.tasks;
    };

  appSso =
    {
      name,
      app,
      cName,
      publicUrl,
      proxyAuth,
      nativeAuth,
      exposed,
      oidcCallback,
      displayName,
      ...
    }:
    {
      # The Pocket ID client.
      #
      # Native mode declares the whole thing — id `<name>`, and a secret
      # generated on first declaration. modules/pocket-id/clients.nix mints it,
      # converges the client at the IdP and hands the container its
      # OIDC_CLIENT_SECRET env file.
      #
      # Proxy mode declares only the copy: the client itself is derived from
      # the webApp's `auth = "oidc"` like every other forward-auth'd app,
      # but what it is CALLED has no mechanical source, so it comes from the
      # same place the app's own row does.
      fleet.ssoClients =
        lib.optionalAttrs nativeAuth {
          "${name}" = {
            inherit displayName;
            inherit (app.presentation) description;
            launchURL = publicUrl;
            callbackURLs = [ oidcCallback ];
            logoutCallbackURLs = [ oidcCallback ];
            inherit (app.auth) allowedGroups;
            # The container: clients.nix writes the env file under each consumer.
            consumers = [ cName ];
          };
        }
        // lib.optionalAttrs (proxyAuth && exposed) {
          "${name}" = {
            inherit displayName;
            inherit (app.presentation) description;
          };
        };
    };

  # The durable things an app owns even before it runs: its database and
  # its bucket.
  appData =
    {
      name,
      postgresEnabled,
      objectStorageEnabled,
      ...
    }:
    {
      # Delegate per-app Postgres entirely to modules/app-db. The
      # presence of the key triggers role + database creation and the
      # per-app env file. LAN access is the single shared
      # `postgres.<baseDomain>:5432` TCP/SNI route (modules/app-db).
      #
      # A private pg link belongs to the namespace owner. Its presence
      # says nothing about how the same app reaches the object store.
      fleet.appDatabases = lib.optionalAttrs postgresEnabled {
        "${name}" = {
          extensions = config.fleet.modules.apps.postgresExtensions.${name} or [ ];
        };
      };

      # Same delegation for the bucket (modules/garage): the key's presence
      # makes the bucket, the access key and the env file.
      fleet.appBuckets = lib.optionalAttrs objectStorageEnabled {
        "${name}" = { };
      };
    };

  # How the app is reached: its bridges, its webApp (router, DNS, probe,
  # tunnel route) and, when asked for, its scrape and dashboard.
  appPublishing =
    {
      name,
      app,
      gateway,
      cName,
      hostname,
      exposed,
      egressEnabled,
      isolatedAuth,
      postgresEnabled,
      objectStorageEnabled,
      proxyAuth,
      ...
    }:
    {
      # The key is emitted for every app, even as `[ ]`: registration is what
      # gives its unit the platform's restart policy and ordering
      # (platform/podman.nix).
      #
      # "traefik" joins the shared bridge for DNS routing, and only while
      # `exposed` (an app with no router has no reason to sit on it). `[ ]`
      # means pasta/netns with NO bridge: egress mode borrows gluetun's netns
      # via extraOptions, and traefik reaches it via the published host port
      # (webApps below). `auth.isolated` swaps the shared bridge for a private
      # one whose membership comes from webApps.isolated; listing "traefik"
      # here as well would re-open the shared path (assertion in
      # platform/isolation.nix).
      fleet.networkRuns."${cName}" = {
        attachments =
          lib.optional (exposed && !egressEnabled && !isolatedAuth) "traefik"
          ++ lib.optional (postgresEnabled && !egressEnabled) "app-db"
          ++ lib.optional (objectStorageEnabled && !egressEnabled) "garage";
        asks = lib.optionals (gateway != null && !egressEnabled) (
          builtins.match "https?://([^:/]+).*" gateway
        );
      };

      # Web exposure — hardcoded internal port 3000. Bridge-routed by default
      # (serviceName on traefik-net). In egress mode the app can't ride
      # traefik-net, so traefik dials the host port gluetun publishes via
      # host.containers.internal — the same escape hatch the TV stack uses.
      # `stage = "off"` emits NO webApp at all, which is what actually removes
      # the ingress: traefik routers, the pi-hole DNS entry, the gatus probe
      # and the Cloudflare route are all materialized from this one attrset
      # (platform/publishing.nix). Dropping it is therefore a real state, not a
      # cosmetic flag — nothing is left listening for that hostname.
      fleet.webApps = lib.optionalAttrs exposed {
        "${name}" = {
          inherit hostname;
          aliases = app.hostnameAliases;
          exposeRemotely = app.stage == "live";
        }
        // {
          isolated = isolatedAuth;
        }
        // (lib.optionalAttrs proxyAuth {
          auth = "oidc";
          inherit (app.auth) authBypassRule;
          authHeaders = app.auth.headers;
          # The webApp is where the derived client reads its group
          # restriction from, so proxy mode routes `auth.allowedGroups`
          # through it rather than declaring the client itself.
          authGroups = app.auth.allowedGroups;
        })
        # gatus probes the real upstream on this path either way; under
        # "proxy" it doubles as the middleware's bypass (publishing.nix
        # appends it), which is what keeps the probe off the IdP.
        // (lib.optionalAttrs (app.auth.healthPath != null) { inherit (app.auth) healthPath; })
        // (
          if egressEnabled then
            {
              serviceUrl =
                if config.fleet.vpnEgress.${app.egress.container}.bridged or false then
                  "http://${config.fleet.allocations.peer "${app.egress.container}-proxy" "exit"}:3000"
                else
                  "http://host.containers.internal:${toString app.egress.hostPort}";
            }
          else
            {
              serviceName = cName;
              port = 3000;
            }
        );
      };

      # Prometheus scrapes the app's own /metrics endpoint (when
      # prometheus.enable). Postgres metrics come from the single
      # shared `app-db-exporter` declared in modules/app-db/exporter.nix —
      # the dashboard breaks them out per-app via the `datname` label.
      # No per-app scrape entry here.
      fleet.prometheusScrapes = lib.optional app.prometheus.enable {
        job_name = cName;
        static_configs = [
          {
            targets = [ "${cName}:3000" ];
            labels = {
              app = name;
            };
          }
        ];
        metrics_path = app.prometheus.path;
      };

      # Grafana dashboard in the "Apps" folder (when supplied). Gated on
      # prometheus.enable alongside the scrape: the dashboard is
      # metrics-driven, so without a scrape it would only render empty
      # panels.
      fleet.grafanaDashboardsByFolder =
        lib.optionalAttrs (app.prometheus.enable && app.prometheus.dashboard != null)
          {
            "Apps"."${cName}" = lib.replaceStrings [ "%APP_NAME%" ] [ name ] (
              builtins.readFile app.prometheus.dashboard
            );
          };
    };

  # The systemd side: the secrets bootstrap, the deploy loop, the
  # container's ordering, and each scheduled task's service, timer and alert.
  appUnits =
    {
      name,
      objectStorageEnabled,
      postgresEnabled,
      app,
      cName,
      appSecretsFile,
      egressEnabled,
      mailEnabled,
      mailEnvDir,
      mailEnvFile,
      taskUnits,
      taskUnitName,
      taskExecStart,
      deployScript,
      ...
    }:
    {
      # One attrset rather than several `systemd.services."x" = …` statements:
      # a unit that must be ABSENT for some apps (the task units) cannot be
      # expressed by mixing
      # `lib.optionalAttrs` with dotted-path definitions of the same attribute.
      systemd.services = {
        # Baseline secrets bootstrap. Generates AUTH_SECRET on first boot
        # and writes the per-app env file. Idempotent: re-running is safe;
        # the env file is created only if missing. Delete the file +
        # rebuild to rotate (invalidates any sessions/JWTs signed with
        # the old AUTH_SECRET).
        "app-${name}-secrets-bootstrap" = {
          description = "Bootstrap app-${name}: generate AUTH_SECRET on first boot";
          before = [ "podman-${cName}.service" ];
          wantedBy = [ "podman-${cName}.service" ];
          after = [ "local-fs.target" ];
          path = [
            pkgs.openssl
            pkgs.coreutils
          ];
          serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            Restart = "on-failure";
            RestartSec = "5s";
          };
          script = ''
            set -eu
            install -d -m 0700 -o ${appsUser.user} -g ${appsUser.group} "${appSecretsBase}/${name}"
            if [ ! -e "${appSecretsFile}" ]; then
              AUTH_SECRET=$(openssl rand -hex 32)
              install -m 0600 -o ${appsUser.user} -g ${appsUser.group} /dev/stdin "${appSecretsFile}" <<EOF
            AUTH_SECRET=$AUTH_SECRET
            EOF
            fi
          '';
        };

        # Auto-deploy. Pulls the image; restarts the container only if the
        # digest actually moved; then health-checks it through traefik. Runs as
        # root (it must restart a system unit) and drops to the operator for podman.
        #
        # No RemainAfterExit — unlike every bootstrap oneshot here, this one has
        # to run again on every tick.
        "app-${name}-deploy" = {
          enable = app.deploy.enable;
          description = "Redeploy app-${name} when a new image lands on the registry";
          # linger-users gates /run/user/1000 → rootless podman → newuidmap.
          after = [
            "network-online.target"
            "linger-users.service"
            "podman-${cName}.service"
          ];
          wants = [
            "network-online.target"
            "linger-users.service"
          ];
          serviceConfig = {
            Type = "oneshot";
            StateDirectory = "app-deploy";
            ExecStart = "${deployScript}/bin/app-${name}-deploy";
          };
        };

        # Container ordering: the secrets bootstrap plus (egress mode) the
        # netns owner and (mail) the relay password's render. The pg +
        # per-app-bootstrap edges are NOT repeated here —
        # appDatabases.consumers already generates both (including the
        # transaction-proof direct podman-pg edge).
        "podman-${cName}" = {
          # A new bootstrap writes the same env file path. Refresh the
          # process too, without hashing credentials into the store.
          restartTriggers =
            lib.optional (egressEnabled && postgresEnabled) (
              let
                db = config.fleet.appDatabases.${name};
              in
              "${db.dbHost}:${toString db.dbPort}"
            )
            ++ lib.optional (egressEnabled && objectStorageEnabled) config.fleet.appBuckets.${name}.endpoint;
          after = [
            "app-${name}-secrets-bootstrap.service"
          ]
          ++ (lib.optional egressEnabled "podman-${app.egress.container}.service")
          ++ (lib.optional mailEnabled "${cName}-smtp-env.service");
          wants = [
            "app-${name}-secrets-bootstrap.service"
          ]
          ++ (lib.optional egressEnabled "podman-${app.egress.container}.service")
          ++ (lib.optional mailEnabled "${cName}-smtp-env.service");
        };
      }
      # SMTP_PASSWORD is the shared relay password from platform/mail, rendered
      # from that one sops source rather than copied, so a rotation touches
      # one file (then restart the app: the render is PartOf it).
      // lib.optionalAttrs mailEnabled {
        "${cName}-smtp-env" = mkSecretRender {
          description = "Render SMTP_PASSWORD for ${cName} from the shared mail relay secret";
          gates = [ "podman-${cName}.service" ];
          dir = mailEnvDir;
          file = mailEnvFile;
          prep = "SMTP_PASSWORD=$(cat ${config.sops.secrets."mail-relay-password".path})";
          content = "SMTP_PASSWORD=$SMTP_PASSWORD";
        };
      }
      // lib.listToAttrs (
        map (t: {
          name = taskUnitName t;
          value = {
            description = "Scheduled task ${t.id} for app-${name}";
            # `requires`, not just `wants`: the whole unit is a podman exec
            # into that container, so without it there is nothing to run.
            # linger-users gates /run/user/1000 → rootless podman → newuidmap.
            after = [
              "podman-${cName}.service"
              "linger-users.service"
            ];
            requires = [
              "podman-${cName}.service"
              "linger-users.service"
            ];
            serviceConfig = {
              Type = "oneshot";
              # No RemainAfterExit: this runs again on every tick.
              TimeoutStartSec = t.timeoutSec;
              # Rootless podman from a system unit — the nextcloud-cron shape.
              User = appsUser.user;
              Environment = "XDG_RUNTIME_DIR=${appsUser.runtimeDir}";
              ExecStart = taskExecStart t;
            };
          };
        }) taskUnits
      );

      systemd.timers = {
        "app-${name}-deploy" = {
          enable = app.deploy.enable;
          description = "Poll the registry for a new app-${name} image";
          wantedBy = [ "timers.target" ];
          timerConfig = {
            # Every 2 min. The safety net, not the path a push takes: the
            # build agent starts the deploy itself when it publishes, and an
            # unchanged tag costs one manifest request.
            OnCalendar = "*:0/2";
            Persistent = true; # catch up if the box was off
            RandomizedDelaySec = 45; # don't have every app hit the registry on the same second
          };
        };
      }
      // lib.listToAttrs (
        map (t: {
          name = taskUnitName t;
          value = {
            description = "Schedule for app-${name} task ${t.id} (${t.schedule})";
            wantedBy = [ "timers.target" ];
            timerConfig = {
              OnCalendar = t.schedule;
              Persistent = true; # a run missed while the box was off still happens
              RandomizedDelaySec = 45; # two apps sharing a minute don't start on the same second
            };
          };
        }) taskUnits
      );

      # A failed run is exactly the thing worth an email — nobody is watching
      # a 04:23 job. Registered only for units that exist: mail.nix asserts
      # every monitoredJobs entry names a real unit with an ExecStart.
      fleet.monitoredJobs = lib.listToAttrs (
        map (t: {
          name = taskUnitName t;
          value = { };
        }) taskUnits
      );
    };

  appContainer =
    {
      name,
      gateway,
      app,
      cName,
      hostname,
      publicUrl,
      appSecretsFile,
      postgresEnabled,
      appDbEnvFile,
      objectStorageEnabled,
      bucketEnvFile,
      mailEnabled,
      mailEnvFile,
      nativeAuth,
      oidcCallback,
      egressEnabled,
      resourceFlags,
      ...
    }:
    {
      # The container itself — pure declarative, identical pattern to
      # every other stack on the box.
      virtualisation.oci-containers.containers = {
        "${cName}" = mkRootlessContainer {
          inherit (app) image;

          environmentFiles = [
            appSecretsFile
          ]
          ++ (lib.optional postgresEnabled appDbEnvFile)
          ++ (lib.optional objectStorageEnabled bucketEnvFile)
          ++ (lib.optional mailEnabled mailEnvFile)
          ++ app.environmentFiles;

          environment = {
            APP_NAME = name;
            APP_HOSTNAME = hostname;
            APP_PUBLIC_URL = publicUrl;
            PORT = "3000";
            # Auth.js v5 / NextAuth sits behind traefik, so the request
            # Host is the public hostname (<name>.<baseDomain>), not the
            # in-container `app-<name>:3000` the framework auto-derives.
            # Without these two, Auth.js bails on every /api/auth/* call
            # with `UntrustedHost`. Set at the platform level since every
            # reverse-proxied app on this PaaS hits the same wall.
            AUTH_TRUST_HOST = "true";
            AUTH_URL = publicUrl;
          }
          # Only while a rename is in progress. Emitted unconditionally, an
          # empty value would still change every app's unit and restart the
          # whole apps fleet on the switch that introduced it.
          // (lib.optionalAttrs (app.hostnameAliases != [ ]) {
            APP_HOSTNAME_ALIASES = lib.concatStringsSep "," app.hostnameAliases;
          })
          // (lib.optionalAttrs (gateway != null) {
            LITELLM_BASE_URL = gateway;
          })
          # The mail relay. The password is NOT here: SMTP_PASSWORD arrives in
          # the rendered env file above, so it never sits in /nix/store.
          // (lib.optionalAttrs mailEnabled {
            SMTP_HOST = config.fleet.mail.smtpHost;
            SMTP_PORT = toString config.fleet.mail.smtpPort;
            SMTP_USER = config.fleet.mail.sender;
            MAIL_TO = config.fleet.mail.alertTo;
          })
          # Native OIDC. The client secret is NOT here — it arrives as
          # OIDC_CLIENT_SECRET in a rendered env file that
          # modules/pocket-id/clients.nix appends to this container (the
          # `consumers` entry above), so it never sits in /nix/store.
          // (lib.optionalAttrs nativeAuth {
            OIDC_ISSUER_URL = config.fleet.sso.issuerUrl;
            OIDC_CLIENT_ID = name;
            OIDC_REDIRECT_URI = oidcCallback;
            OIDC_PROVIDER_ID = "pocket-id";
            OIDC_PROVIDER_NAME = "Pocket ID";
            # `groups` is what lets an app read the user's Pocket ID groups
            # out of the ID token.
            OIDC_SCOPES = "openid profile email groups";
          })
          // app.env;

          # Every app image lives on the box's own zot, which serves
          # anonymous reads — container pulls carry no credential at all.
          #
          # `--init`: every app here is node as PID 1, and node does not reap.
          # An app that spawns processes (a headless browser, say) leaves each
          # orphaned grandchild as a zombie holding a pid until the container's
          # 2048 ceiling, where it can no longer fork and dies. catatonit is
          # PID 1 instead; signals still reach the app, which podman forwards
          # through it. Platform-wide rather than per app because we build these
          # images and the rule is ours, like port 3000.
          join = app.egress.container;
          beforeJoin = [ "--init" ];
          extraOptions = resourceFlags;
        };
      };
    };

  mkApp =
    name: raw:
    let
      # Storage, task dependencies, publications and namespace must all
      # consume the same assignment. The registry holds the module default.
      app =
        raw
        // lib.optionalAttrs (raw.egress.container != null) {
          egress = raw.egress // {
            container = config.fleet.exitPlacement."app-${name}".exit;
          };
        };
      ctx = mkAppCtx name app;
    in
    lib.foldl' lib.recursiveUpdate { } (
      map (piece: piece ctx) [
        appAssertions
        appSso
        appData
        appPublishing
        appUnits
        appContainer
      ]
    );
in
{
  # `fleet.modules.apps.enable` and the whole `fleet.apps` option tree are
  # DECLARED by the platform (platform/apps-options.nix): the control
  # plane reads the registry and must evaluate without this file.
  # This module is the implementation — what an entry materializes into.

  # Per-path assembly, NOT `config = lib.mkMerge fragments`: the
  # fragment list depends on `config.fleet.apps`, so a definition
  # spanning the whole `fleet` attrset would force the list while
  # resolving `fleet.apps` itself — infinite recursion. Keeping every
  # contributed path explicit (one level below fleet/systemd/...)
  # lets `fleet.apps` resolve without forcing the fragments. A new
  # output path in mkApp must be registered here too.
  config =
    let
      fragments = lib.mapAttrsToList mkApp cfg;
      attrsOpt = path: lib.mkMerge (map (f: lib.attrByPath path { } f) fragments);
      listOpt = path: lib.concatLists (map (f: lib.attrByPath path [ ] f) fragments);
      # Every key a fragment may emit, by prefix. attrNames doesn't
      # force values, so this map is recursion-safe; a mkApp output
      # key missing here fails eval below instead of being silently
      # discarded.
      registered = {
        "" = [
          "assertions"
          "fleet"
          "systemd"
          "virtualisation"
        ];
        fleet = [
          "appBuckets"
          "appDatabases"
          "networkRuns"
          "monitoredJobs"
          "ssoClients"
          "webApps"
          "prometheusScrapes"
          "grafanaDashboardsByFolder"
        ];
        systemd = [
          "services"
          "timers"
        ];
        virtualisation = [ "oci-containers" ];
      };
      unregistered = lib.unique (
        lib.concatMap (
          f:
          lib.subtractLists registered."" (lib.attrNames f)
          ++
            lib.concatMap
              (p: map (k: "${p}.${k}") (lib.subtractLists registered.${p} (lib.attrNames (f.${p} or { }))))
              [
                "fleet"
                "systemd"
                "virtualisation"
              ]
        ) fragments
      );
    in
    lib.mkIf config.fleet.modules.apps.enable {
      assertions = listOpt [ "assertions" ] ++ [
        {
          assertion = unregistered == [ ];
          message = "modules/apps: mkApp emits unregistered option path(s): ${lib.concatStringsSep ", " unregistered} — register them in the per-path assembly.";
        }
      ];

      fleet = {
        # Each managed web app listens on 3000 in the selected namespace.
        exitTenants = lib.mapAttrs' (
          name: app:
          lib.nameValuePair "app-${name}" {
            app = name;
            exit = app.egress.container;
            tcpListeners = [ 3000 ];
          }
        ) (lib.filterAttrs (_: app: app.egress.container != null) cfg);
        appBuckets = attrsOpt [
          "fleet"
          "appBuckets"
        ];
        appDatabases = attrsOpt [
          "fleet"
          "appDatabases"
        ];
        monitoredJobs = attrsOpt [
          "fleet"
          "monitoredJobs"
        ];
        networkRuns = attrsOpt [
          "fleet"
          "networkRuns"
        ];
        ssoClients = attrsOpt [
          "fleet"
          "ssoClients"
        ];
        webApps = attrsOpt [
          "fleet"
          "webApps"
        ];
        prometheusScrapes = listOpt [
          "fleet"
          "prometheusScrapes"
        ];
        grafanaDashboardsByFolder = attrsOpt [
          "fleet"
          "grafanaDashboardsByFolder"
        ];
      };

      virtualisation.oci-containers.containers = attrsOpt [
        "virtualisation"
        "oci-containers"
        "containers"
      ];

      systemd.services = attrsOpt [
        "systemd"
        "services"
      ];
      systemd.timers = attrsOpt [
        "systemd"
        "timers"
      ];
    };
}
