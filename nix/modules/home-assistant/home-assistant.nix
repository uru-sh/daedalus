# home-assistant: the home-automation hub. One container in the HOST's network
# namespace, its recorder on the shared app-db cluster, sign-in through a
# vendored component, published on the LAN and the tunnel. What bites, and why
# it is built this way, is in AGENTS.md beside this file.
#
# What runs where:
#   home-assistant    :8123 on the host, closed in the firewall: traefik is the way in,
#                     over `host.containers.internal`. Two multicast ports are open on the
#                     LAN interface for discovery (mDNS 5353, SSDP 1900)
#   the image         built here on the pinned upstream one, with the Python packages the
#                     vendored components need and upstream does not ship
#   configuration     assets/configuration.yaml. Nix fills in the `@name@` values, checks
#                     that it parses, and mounts it read-only. Its three `!include`s are the
#                     writable files of the UI's automation, script and scene editors
#   secrets           `!env_var` in that file, never a value in the store
#   recorder          `fleet.appDatabases.home_assistant`, by the cluster's public name
#   components        read-only from pinned trees: auth_oidc (sign-in), local_openai (Assist
#                     over the model gateway), ember_mug (Bluetooth)
#
# The host brings:
#   fleet.modules.home-assistant.enable      the switch (default off, as every catalog module)
#   fleet.modules.home-assistant.components  rev and hash of each vendored component
#   fleet.images.home-assistant-llm          the digest-pinned upstream image
#   site/vault/modules/home-assistant/env.sops  HA_LATITUDE, HA_LONGITUDE, HA_PROMETHEUS_TOKEN
#   for Bluetooth, a D-Bus relay on the host that presents the bus with a matching uid

{
  config,
  appFolder,
  appRun,
  lib,
  pkgs,
  mkDotenvSecret,
  mkLocalImage,
  mkRootlessContainer,
  mkSecretRender,
  ...
}:

let
  inherit (config.fleet) offers;
  hostname = "homeassistant.${config.fleet.baseDomain}";
  url = "https://${hostname}";

  configDir = appFolder "home-assistant" "config";

  # The Home Assistant release this box runs — the ONLY place it is pinned.
  # assets/image/Containerfile builds FROM it (ARG BASE), and the built
  # tag takes its version from it. Moved from System › Updates (the
  # `home-assistant-llm` row rewrites this line); then the psycopg2 check in
  # the Containerfile.
  haBase = config.fleet.images.home-assistant-llm;

  haImage = mkLocalImage {
    name = "home-assistant-llm";
    bases.BASE = haBase;
    contextDir = ./assets/image;
    gates = [ "podman-home-assistant.service" ];
  };

  # The rev and hash of each vendored component are the host's pins
  # (`components`), like an image's; the hash covers the unpacked tree, so
  # bumping the rev without the hash fails the build.
  pins = config.fleet.modules.home-assistant.components;

  # Pocket ID OIDC client/RP.
  oidcAuth = pkgs.fetchFromGitHub {
    owner = "christiaangoossens";
    repo = "hass-oidc-auth";
    inherit (pins.auth_oidc) rev hash;
  };

  # Conversation agent against an OpenAI-compatible endpoint — here the
  # LiteLLM gateway, so Assist rides the same cost tracking, key auth
  # and model routing as everything else on the box. Home Assistant's
  # BUILT-IN openai_conversation cannot do this: it has no base_url
  # option at all (grep the component — hence upstream discussion
  # #3398), so a third-party client is the only path to a local model
  # through the gateway.
  #
  # Vendored from a pinned tag, same as auth_oidc: no HACS, nothing
  # fetched at runtime.
  localOpenai = pkgs.fetchFromGitHub {
    owner = "skye-harris";
    repo = "hass_local_openai_llm";
    inherit (pins.local_openai) rev hash;
  };

  # Ember mug — a BLE device that must be CONNECTED to, not merely
  # listened for (iot_class local_polling). It therefore depends on the
  # fd-passing half of the host's D-Bus relay: BlueZ hands out a
  # descriptor for GATT notifications, and dbus-fast raises rather than
  # falling back if that cannot be negotiated. It will not connect: AGENTS.md.
  emberMug = pkgs.fetchFromGitHub {
    owner = "sopelj";
    repo = "hass-ember-mug-component";
    inherit (pins.ember_mug) rev hash;
  };

  # Not /run/home-assistant: systemd wipes a RuntimeDirectory named
  # after a unit when that unit stops, which would silently empty the
  # rendered file underneath the running container.
  dbEnvDir = "/run/home-assistant-db";
  dbEnvFile = "${dbEnvDir}/env";
  promTokenDir = "/run/home-assistant-prom-token";

  # The YAML itself lives at assets/configuration.yaml — the fleet
  # convention for a real config file (traefik and registry do
  # this). `writeText` is reserved here for configs COMPUTED from nix
  # data, which this is not: it is a static document with a few values
  # substituted in, each of which is already a fact nix knows.
  substitutedConfigurationYaml = pkgs.replaceVars ./assets/configuration.yaml {
    inherit (config.time) timeZone;
    inherit (config.fleet.modules.home-assistant.place) country currency;
    elevation = toString config.fleet.modules.home-assistant.place.elevation;
    inherit url;
    inherit (config.fleet) lanIp;
    traefikSubnet = config.fleet.bridgeSubnets.traefik;
    inherit (config.fleet.sso) issuerUrl;
  };

  # The file the container actually mounts: byte-identical to the
  # substituted asset, but only produced if it parses. Schema validation
  # is out of reach in a nix build (it needs a live Home Assistant with
  # every integration importable) — this is the syntax half, which is
  # the half an edited-and-substituted file gets wrong.
  configurationYaml =
    pkgs.runCommand "home-assistant-configuration-checked.yaml"
      {
        nativeBuildInputs = [ (pkgs.python3.withPackages (ps: [ ps.pyyaml ])) ];
      }
      ''
        python3 ${./assets/check-config-yaml.py} ${substitutedConfigurationYaml}
        cp ${substitutedConfigurationYaml} $out
      '';
in
{
  options.fleet.modules.home-assistant.enable = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "Home Assistant, the home-automation hub (host netns).";
  };
  options.fleet.modules.home-assistant.components =
    let
      pin =
        component:
        lib.mkOption {
          description = "The pinned tag or commit of the vendored `${component}` custom component and the hash of its unpacked tree. A host pin: a bump is a config change, not an engine one.";
          type = lib.types.submodule {
            options = {
              rev = lib.mkOption { type = lib.types.nonEmptyStr; };
              hash = lib.mkOption { type = lib.types.nonEmptyStr; };
            };
          };
        };
    in
    {
      auth_oidc = pin "auth_oidc";
      local_openai = pin "local_openai";
      ember_mug = pin "ember_mug";
    };
  options.fleet.modules.home-assistant.place = {
    country = lib.mkOption {
      type = lib.types.strMatching "[A-Z]{2}";
      example = "NZ";
      description = "Two letters. The regional defaults Home Assistant starts from.";
    };
    currency = lib.mkOption {
      type = lib.types.strMatching "[A-Z]{3}";
      example = "NZD";
      description = "The unit that costs are shown in.";
    };
    elevation = lib.mkOption {
      type = lib.types.int;
      default = 0;
      description = "Metres above the sea, about. It refines sunrise and sunset by less than a second.";
    };
  };

  options.fleet.modules.home-assistant.exposeRemotely = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "Publish it through the tunnel as well as on the LAN.";
  };
  config = lib.mkIf config.fleet.modules.home-assistant.enable {

    fleet.manualPins = lib.mkMerge [
      haImage.pins
      {
        home-assistant-llm = {
          upstream = "home-assistant/core";
          note = "After a bump, check psycopg2 is still in the image (the Containerfile says how).";
        };
      }
    ];

    # The gateway key Assist talks through. Declared rather than minted by
    # hand for the reason the others were: an undeclared key converges
    # nothing, and this one still allowed a model name the gateway had
    # stopped answering. No `consumers`: Home Assistant keeps the value in
    # its own config entry (Settings › Devices & Services › LiteLLM), not
    # in an environment variable, so the value is read from the state file
    # and entered there once — the same hand-off the conversation subentry
    # already needs (a deferred follow-up).
    fleet.services.gatewayClients.home-assistant = {
      models = [
        "smart"
      ];
    };
    # Host netns — the `--network=host` flag lives in extraOptions, and
    # this empty list is its mandatory registry entry.
    fleet.networkRuns.home-assistant.attachments = [ ];

    fleet.logStacks.home-assistant = [ "home-assistant" ];

    # Container runs as root (s6-overlay), so uid 0 → the host operator.
    fleet.statePaths = {
      "${configDir}" = { };
      # Mountpoints for the vendored components below — declared so a
      # fresh restore has them operator-owned rather than podman-created.
      "${configDir}/custom_components" = { };
      "${configDir}/custom_components/auth_oidc" = { };
      "${configDir}/custom_components/local_openai" = { };
      "${configDir}/custom_components/ember_mug" = { };
      # `!include` targets. Empty is valid YAML here (parses as null),
      # which is exactly what stock Home Assistant ships.
      "${configDir}/automations.yaml".type = "f";
      "${configDir}/scripts.yaml".type = "f";
      "${configDir}/scenes.yaml".type = "f";
    };

    # Recorder's database on the shared cluster. `consumers` orders this
    # container after the bootstrap AND after pg itself.
    fleet.appDatabases.home_assistant.consumers = [ "home-assistant" ];

    # The bootstrap writes DATABASE_URL against `pg:5432`, a bridge name
    # the host netns cannot resolve. home-assistant-db-env writes it again
    # with the cluster's public name: direct TLS through traefik, the name and
    # the system roots checked. The password is hex, so no URL-encoding.
    systemd.services.home-assistant-image-build = haImage.service;

    # The Bluetooth integration probes the bus during startup; without
    # this the relay may not be listening yet and Bluetooth comes up
    # disabled until something restarts the container.
    systemd.services.podman-home-assistant = {
      after = [ "ha-dbus-relay.service" ];
      wants = [ "ha-dbus-relay.service" ];
    };

    systemd.services.home-assistant-db-env = mkSecretRender {
      description = "Render the Home Assistant recorder DB URL for the host netns";
      gates = [ "podman-home-assistant.service" ];
      after = [ "app-db-home_assistant-bootstrap.service" ];
      wants = [ "app-db-home_assistant-bootstrap.service" ];
      dir = dbEnvDir;
      file = dbEnvFile;
      prep = ''
        DB_PWD=$(grep '^POSTGRES_PASSWORD=' ${config.fleet.appDatabases.home_assistant.envFile} | head -1 | cut -d= -f2-)
        [ -n "$DB_PWD" ] || { echo "POSTGRES_PASSWORD missing from the app-db env file" >&2; exit 1; }
      '';
      content = "HA_DB_URL=postgresql://home_assistant:$DB_PWD@postgres.${config.fleet.baseDomain}:5432/home_assistant?sslmode=verify-full&sslrootcert=system&sslnegotiation=direct&plugin=recorder_pool";
    };

    # HA_PROMETHEUS_TOKEN — a long-lived access token minted against the
    # owner account — plus HA_LATITUDE / HA_LONGITUDE, the home
    # coordinates configuration.yaml pulls in with `!env_var`. Edit with
    # `sops env.sops`; the container reads the file directly
    # (environmentFiles below), so a change needs a container restart.
    sops.secrets."home-assistant-env" = mkDotenvSecret (
      config.fleet.site.moduleVault + "/home-assistant/env.sops"
    );

    # prometheus `credentials_file` wants a file holding ONLY the token,
    # but env.sops is a full dotenv — the usual extract-at-boot idiom
    # (mkSecretRender).
    systemd.services.home-assistant-prom-token = mkSecretRender {
      description = "Render the Home Assistant long-lived token as a bare bearer token";
      gates = lib.optional (offers ? monitoring) "podman-${offers.monitoring.run}.service";
      dir = promTokenDir;
      file = "${promTokenDir}/token";
      prep = ''
        TOKEN=$(grep '^HA_PROMETHEUS_TOKEN=' ${
          config.sops.secrets."home-assistant-env".path
        } | head -1 | cut -d= -f2-)
      '';
      content = "$TOKEN";
    };

    # This stack owns the token, so it contributes the mount rather than
    # monitoring.nix reaching into another stack's /run dir. The DIR is
    # mounted, not the file: a single-file bind pins the old inode, so a
    # rotation would not be seen until prometheus restarted. Without
    # monitoring there is nothing to mount it in.
    virtualisation.oci-containers.containers.${offers.monitoring.run or null}.volumes = [
      "${promTokenDir}:/run/secrets/home-assistant-prom-token:ro"
    ];

    # Not `webApps.metrics.enable` — that shortcut scrapes
    # `<serviceName>:<port>` over traefik-net, and this stack is host-netns
    # with no container DNS name. Prometheus reaches it the same way it
    # reaches node-exporter.
    fleet.prometheusScrapes = [
      {
        job_name = "home-assistant";
        metrics_path = "/api/prometheus";
        # Home Assistant re-derives every entity's metrics per scrape;
        # 60s keeps that off the critical path (the default 15s buys
        # nothing for state that changes on device events, not on a timer).
        scrape_interval = "60s";
        authorization = {
          type = "Bearer";
          credentials_file = "/run/secrets/home-assistant-prom-token/token";
        };
        static_configs = [ { targets = [ "host.containers.internal:8123" ]; } ];
      }
    ];

    fleet.grafanaDashboardsByFolder."Services".home-assistant =
      builtins.readFile ./assets/dashboard.json;

    # Pocket ID client, its secret generated on the box and rendered into the
    # container as HA_OIDC_CLIENT_SECRET (the name configuration.yaml reads).
    fleet.ssoClients.home-assistant = {
      displayName = "Home Assistant";
      description = "Home automation";
      launchURL = url;
      callbackURLs = [ "${url}/auth/oidc/callback" ];
      logoutCallbackURLs = [ url ];
      consumers = [ "home-assistant" ];
      consumerEnv.secret = "HA_OIDC_CLIENT_SECRET";
    };

    fleet.webApps.home-assistant = {
      inherit hostname;
      # Host netns — no container DNS name to dial.
      serviceUrl = "http://host.containers.internal:8123";
      inherit (config.fleet.modules.home-assistant) exposeRemotely;
      # Static, unauthenticated, and cheap — a crisper gatus assertion
      # than "/" (which is a 200 shell regardless of app health).
      healthPath = config.fleet.moduleDefinitions.home-assistant.native.routes.home-assistant.probe;
    };

    # Multicast discovery, LAN interface only. Without these the kernel
    # drops mDNS responses and SSDP announcements and zeroconf/ssdp find
    # nothing. Both are link-local by design; neither is
    # routable off the segment.
    fleet.inboundSockets = {
      home-assistant-mdns = {
        port = 5353;
        proto = "udp";
        lanOnly = true;
      };
      home-assistant-ssdp = {
        port = 1900;
        proto = "udp";
        lanOnly = true;
      };
    };

    virtualisation.oci-containers.containers.home-assistant = mkRootlessContainer {
      # Built by home-assistant-image-build below; the tag carries the
      # build-context hash, so changing the base digest or the pinned
      # demoji version produces a new tag and restarts this container.
      inherit (haImage) image;

      volumes = [
        "${configDir}:/config"
        "${configurationYaml}:/config/configuration.yaml:ro"
        "${oidcAuth}/custom_components/auth_oidc:/config/custom_components/auth_oidc:ro"
        "${localOpenai}/custom_components/local_openai:/config/custom_components/local_openai:ro"
        "${emberMug}/custom_components/ember_mug:/config/custom_components/ember_mug:ro"
        # BlueZ lives on the D-Bus SYSTEM bus, so Bluetooth needs a socket
        # rather than a device node. NOT the real /run/dbus: this
        # container claims uid 0 while the bus sees the operator, and D-Bus
        # rejects that mismatch outright. The host's ha-dbus-relay
        # re-presents the bus with a matching uid. Mounted rw — connecting
        # to a unix socket needs write permission on the socket inode.
        "/run/ha-dbus:/run/ha-dbus"
      ];

      environment = (appRun "home-assistant" "home-assistant").environment // {
        # Point every D-Bus client in the container at the uid-rewriting
        # relay instead of the real bus (see the volume above).
      };

      # HA_DB_URL from the render above; HA_LATITUDE / HA_LONGITUDE (the
      # home coordinates configuration.yaml reads via !env_var) from
      # env.sops, which also carries HA_PROMETHEUS_TOKEN — Home Assistant
      # ignores that one. HA_OIDC_CLIENT_SECRET is appended by
      # modules/pocket-id/clients.nix from the `consumers` list above.
      environmentFiles = [
        dbEnvFile
        config.sops.secrets."home-assistant-env".path
      ];

      networkVariant = "hostDiscovery";
      extraOptions = [
        # NOT --cap-add=NET_ADMIN/NET_RAW, though Home Assistant's repair
        # notification asks for it: the kernel tests them against the INITIAL
        # user namespace, so they only add privilege (AGENTS.md).
        #
        # Home Assistant's own s6 gracetime is 240s; give it room to flush
        # the recorder queue and close its DB connections rather than
        # being SIGKILLed 10s into a reboot.
        "--stop-timeout=120"
      ];
    };
  };
}
