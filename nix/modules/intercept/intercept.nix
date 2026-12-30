# intercept: a man-in-the-middle proxy for this box's own containers
# (mitmproxy, MIT). A container attached to it sends every outbound HTTP and
# HTTPS request through it, so each can be seen, or answered by a rule instead
# of the real upstream. A request no rule claims passes unchanged. What bites is
# in AGENTS.md beside this file.
#
# Attach a container with one line in the TENANT's own module, inside its switch:
#   fleet.intercept.tenants.<container>.note = "why it is attached";
# It then gets the `intercept` bridge, the proxy variables, the CA at
# /etc/intercept with the variables that name it, and an order after the proxy.
# Delete the line and the next rebuild puts it back on its own path. Anything
# that is not HTTP (Postgres, SMTP, DNS) never goes through the proxy.
#
# A rule is one file, assets/addons/rules/<id>.py: a plain mitmproxy script
# (https://docs.mitmproxy.org/stable/addons/overview/), loaded in name order
# before tap.py. It owes one line, `flow.metadata["rule"] = "<id>"`, on each flow
# it answers or changes; its docstring is its description on the page. Set
# flow.response in `request` to skip the upstream (the only way for a host that
# does not exist), or edit it in `response`. A change is a rebuild, which
# restarts the proxy and empties mitmweb.
#
# What runs where:
#   :8080          the proxy, on the tenants' bridge
#   :8081          mitmweb, `mitm.<domain>`: every flow in full, the last 2000 of them
#   :8082          /metrics for Prometheus, /api/state for Network › Intercept
#   intercept-ca   makes the CA once under <machineState>/intercept (assets/ca.sh)
# assets/addons/tap.py writes one JSON line per request to the log: method, host,
# path (sensitive query values taken out), status, sizes, time and tenant, never
# a header or a body.
#
# Rotate the CA: delete <machineState>/intercept, then `systemctl restart
# intercept-ca podman-intercept` and each tenant.

{
  config,
  lib,
  pkgs,
  mkRootlessContainer,
  ...
}:

let
  cfg = config.fleet.intercept;

  image = config.fleet.images.intercept;
  version = lib.head (builtins.match "[^:]+:([^@]+)@.*" image);

  proxyPort = 8080;
  webPort = 8081;
  apiPort = 8082;
  proxyUrl = "http://intercept:${toString proxyPort}";

  caDir = "${config.fleet.machineState}/intercept";
  trustDir = "/run/intercept-trust";
  confdir = "/home/mitmproxy/.mitmproxy";

  caScript = pkgs.writeShellApplication {
    name = "intercept-ca";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.openssl
    ];
    text = ''
      CA_DIR=${lib.escapeShellArg caDir}
      OWNER=${lib.escapeShellArg config.fleet.appsUser.user}
      GROUP=${lib.escapeShellArg config.fleet.appsUser.group}
      CN=${lib.escapeShellArg "${config.networking.hostName} intercept CA"}
      TRUST_DIR=${lib.escapeShellArg trustDir}
      SYSTEM_BUNDLE=${lib.escapeShellArg "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt"}
      ${builtins.readFile ./assets/ca.sh}
    '';
  };

  tenantNotes = lib.mapAttrs (_: t: t.note) cfg.tenants;

  # Every rules/<id>.py, each loaded as its own script, before tap.py so the
  # tap's hooks run last and see what a rule did.
  ruleFiles = lib.sort lib.lessThan (
    lib.attrNames (
      lib.filterAttrs (n: t: t == "regular" && lib.hasSuffix ".py" n) (
        builtins.readDir ./assets/addons/rules
      )
    )
  );

  tenantEnv = {
    HTTP_PROXY = proxyUrl;
    HTTPS_PROXY = proxyUrl;
    http_proxy = proxyUrl;
    https_proxy = proxyUrl;
    NO_PROXY = "localhost,127.0.0.1,::1";
    no_proxy = "localhost,127.0.0.1,::1";
    NODE_USE_ENV_PROXY = "1";
    SSL_CERT_FILE = "/etc/intercept/ca-bundle.crt";
    REQUESTS_CA_BUNDLE = "/etc/intercept/ca-bundle.crt";
    CURL_CA_BUNDLE = "/etc/intercept/ca-bundle.crt";
    NODE_EXTRA_CA_CERTS = "/etc/intercept/ca.crt";
  };
in
{
  # Declared whatever the switch says: tenants write to it from their own
  # modules, and a stack that is off must not break their evaluation.
  options.fleet.intercept.tenants = lib.mkOption {
    type = lib.types.attrsOf (
      lib.types.submodule {
        options.note = lib.mkOption {
          type = lib.types.str;
          default = "";
          description = "Why this container is attached, shown on Network › Intercept.";
        };
      }
    );
    default = { };
    description = ''
      Containers whose outbound HTTP(S) goes through the intercept proxy,
      keyed by container name. Written by each tenant's own module.
    '';
  };

  options.fleet.modules.intercept.enable = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "intercept — the man-in-the-middle proxy containers can be attached to.";
  };

  config = lib.mkIf config.fleet.modules.intercept.enable (
    lib.mkMerge [
      {
        fleet.homeRuns = [ "intercept" ];
        fleet.sharedBridges.intercept = [ "intercept" ];
        fleet.networkRuns.intercept.priority = [
          "iso-mitm"
          "intercept"
          "monitoring"
          "daedalus-services-intercept"
        ];
        fleet.networkRuns.intercept.attachments = [
          "intercept"
          "monitoring"
          "daedalus-services-intercept"
        ];
        fleet.daedalus.interceptReader = {
          bridge = "daedalus-services-intercept";
          host = "intercept";
          port = apiPort;
        };

        fleet.logStacks.intercept = [ "intercept" ];
        fleet.daedalus.metricInputs."network.intercept.metrics" = "INTERCEPT";

        # mitmweb's UI. Admins only: its flows hold every tenant's secrets.
        fleet.webApps.mitm = {
          serviceName = "intercept";
          port = webPort;
          auth = "oidc";
          authGroups = [ "admins" ];
          isolated = true;
          proxyProof = true;
          # A static file mitmweb serves without signing in: a 502 when
          # mitmweb is down, where the gated pages would answer 403 anyway.
          healthPath = "/static/favicon.ico";
        };
        fleet.bridgeSubnets.iso-mitm = lib.mkDefault (
          config.fleet.allocations.subnet "iso-mitm" "10.89.36.0/24"
        );

        # The gate's client: its consent copy and logo (custom/sso-logos/mitm.png).
        fleet.ssoClients.mitm = {
          displayName = "mitmproxy";
          description = "What the attached containers send, and what comes back";
        };

        fleet.prometheusScrapes = [
          {
            job_name = "intercept";
            static_configs = [ { targets = [ "intercept:${toString apiPort}" ]; } ];
          }
        ];

        # Network › Intercept: the version and the tenants nix declared (so the
        # tab lists them with the proxy down). The state is the controller's
        # (`network.intercept.state`): 6.1.6 took the app off the proxy's API.
        fleet.dashboard.intercept = {
          env = {
            INTERCEPT_VERSION = version;
            INTERCEPT_TENANTS = builtins.toJSON tenantNotes;
          };
        };

        systemd.services.intercept-ca = {
          description = "Mint the intercept CA and render its tenants' trust bundle";
          wantedBy = [ "multi-user.target" ];
          before = [ "podman-intercept.service" ];
          after = [ "local-fs.target" ];
          serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            ExecStart = lib.getExe caScript;
          };
        };

        systemd.services.podman-intercept = {
          requires = [ "intercept-ca.service" ];
          after = [ "intercept-ca.service" ];
        };

        virtualisation.oci-containers.containers.intercept = mkRootlessContainer {
          inherit image;
          cmd = [
            "mitmweb"
            "--mode"
            "regular@${toString proxyPort}"
            "--web-host"
            "0.0.0.0"
            "--web-port"
            (toString webPort)
            "--set"
            "web_open_browser=false"
            "--set"
            "confdir=${confdir}"
            # Its own info lines are one "server connect" per connection
            # (and the start-up URL with mitmweb's own token, which the
            # addon makes inert anyway).
            "--set"
            "termlog_verbosity=warn"
            # Large bodies stream through instead of being held in memory.
            "--set"
            "stream_large_bodies=2m"
            # Dial the upstream only when a request needs it, so a rule can
            # answer for a host that does not exist (eager connects on
            # CONNECT and fails before any rule runs).
            "--set"
            "connection_strategy=lazy"
          ]
          ++ lib.concatMap (f: [
            "-s"
            "/addons/rules/${f}"
          ]) ruleFiles
          ++ [
            "-s"
            "/addons/tap.py"
          ];
          environment = {
            INTERCEPT_API_PORT = toString apiPort;
            INTERCEPT_TENANTS = builtins.toJSON tenantNotes;
          };
          volumes = [
            "${caDir}:${confdir}"
            "${./assets/addons}:/addons:ro"
          ];
        };
      }

      # Every tenant: the bridge, the variables, the trust, the ordering.
      {
        fleet.networkRuns = lib.mapAttrs (_: _: { attachments = [ "intercept" ]; }) cfg.tenants;

        virtualisation.oci-containers.containers = lib.mapAttrs (_: _: {
          environment = tenantEnv;
          volumes = [ "${trustDir}:/etc/intercept:ro" ];
        }) cfg.tenants;

        systemd.services = lib.mapAttrs' (
          name: _:
          lib.nameValuePair "podman-${name}" {
            requires = [ "intercept-ca.service" ];
            wants = [ "podman-intercept.service" ];
            after = [
              "intercept-ca.service"
              "podman-intercept.service"
            ];
          }
        ) cfg.tenants;
      }
    ]
  );
}
