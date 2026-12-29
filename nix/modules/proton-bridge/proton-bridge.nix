# proton-bridge: Proton Mail Bridge without a screen, the mailbox as IMAP and
# SMTP for exactly one client, an MCP server that joins this container's network
# namespace. Nothing else can reach it, by design; AGENTS.md beside this file
# says why, and what bites.
#
# What runs where:
#   proton-bridge            Bridge under bridge-supervisor (supervisor/main.go), in a
#                            nix-built image. IMAP 127.0.0.1:1143, SMTP 127.0.0.1:1025
#   127.0.0.1:1189           the supervisor's GET /v1/account: the endpoints, Bridge's
#                            certificate and the Bridge password, for the one client
#   proton-bridge-imap-watch every five minutes: restarts a Bridge whose IMAP hangs
#   /var/lib/proton-bridge   the vault, the mail cache and its index (uid 2001, 0700)
#   /run/proton-bridge-status/status.json   what Communications reads, and all it reads
#
# The firewall, in the container's own network namespace:
#   in   the gateway's fixed address to the client's port, when there is a client
#   out  loopback and replies; the client nothing more; Bridge also DNS to its
#        gateway, then every private range rejected, then the internet
#   v6   dropped
#
# A new release: set the version and both hashes to lib.fakeHash, build, paste
# what each mismatch reports. Read the release notes first.
#
# Signing in, once, on a terminal of the server: `sudo proton-bridge-cli`. It
# stops the service, opens Bridge's shell, and starts the service again on exit.
#   login   user name, password, the code (TOTP: an account with only a security
#           key cannot sign in here). If it prints a URL, open it in a browser,
#           then ENTER
#   info    the addresses, ports and the Bridge password
#   exit    fine in the middle of a sync: the service goes on with it
#
# The host brings:
#   fleet.modules.proton-bridge.enable    the switch (default off, as every catalog module)
#   fleet.modules.proton-bridge.release   version, hash, vendorHash of the Bridge release
#   fleet.manualPins.proton-bridge        its Updates row, beside the values
#   fleet.modules.proton-bridge.client    optional: the one client; its container joins
#                                         `proton-bridge-netns`, its unit takes `clientService`
#   site/vault/modules/proton-bridge/env.sops   BRIDGE_VAULT_KEY (`head -c 32 /dev/urandom | base64`)
#   site/network.json                     the bridge `proton-mail` (a /24) and, with a client,
#                                         the peer `proton-mail.litellm`

{
  config,
  lib,
  pkgs,
  enginePath,
  mkDotenvSecret,
  mkRootlessContainer,
  ...
}:

let
  cfg = config.fleet.modules.proton-bridge;
  # Release notes: github.com/ProtonMail/proton-bridge/releases. The host's
  # three values move together (see the header).
  bridgeVersion = cfg.release.version;
  bridge =
    lib.warnIf (lib.versionAtLeast pkgs.protonmail-bridge.version bridgeVersion)
      "proton-bridge.nix: stock protonmail-bridge (${pkgs.protonmail-bridge.version}) has reached the pinned ${bridgeVersion}; the override can go"
      (
        pkgs.protonmail-bridge.overrideAttrs (
          finalAttrs: _: {
            version = bridgeVersion;
            src = pkgs.fetchFromGitHub {
              owner = "ProtonMail";
              repo = "proton-bridge";
              rev = "v${finalAttrs.version}";
              inherit (cfg.release) hash;
            };
            inherit (cfg.release) vendorHash;
          }
        )
      );

  # supervisor/main.go, compiled inside Bridge's own tree: it imports the
  # generated gRPC client of this very release, and every module it needs is
  # one Bridge already pins, so the vendor hash is Bridge's.
  supervisor = bridge.overrideAttrs (_: {
    pname = "proton-bridge-supervisor";
    subPackages = [ "cmd/bridge-supervisor" ];
    postPatch = ''
      mkdir -p cmd/bridge-supervisor
      cp ${./supervisor}/*.go cmd/bridge-supervisor/
    '';
    postInstall = "";
    meta.mainProgram = "bridge-supervisor";
  });

  # What Bridge reports Proton's API as its platform (the desktop app sends
  # the OS's name), and the os-release it reads.
  platform = "NixOS ${config.system.nixos.release}";

  # pass without its clipboard and dmenu extras (X11, Wayland): only the
  # store is used.
  pass = pkgs.pass.override {
    x11Support = false;
    waylandSupport = false;
    dmenuSupport = false;
  };

  uid = 2001; # container uid -> host 102000; no other stack uses it
  stateDir = "/var/lib/proton-bridge";
  # tmpfs; not /run/proton-bridge, which is the unit's own RuntimeDirectory
  # and goes whenever the container stops.
  statusDir = "/run/proton-bridge-status";
  unit = "podman-proton-bridge.service";

  network = "proton-mail";
  subnet = config.fleet.allocations.subnets."proton-mail";
  gateway = config.fleet.allocations.gateway24 network; # aardvark, the only DNS the fence allows

  # The host's one client (an MCP server) shares this namespace. Its port is
  # the fence's one opening, for litellm at a fixed address on this bridge;
  # its uid may send nothing but replies (the rules below).
  mcp = cfg.client != null;
  mcpUid = cfg.client.uid;
  mcpPort = cfg.client.port;
  litellmIp = config.fleet.allocations.peer "proton-mail" "litellm";

  entrypoint = pkgs.writeShellApplication {
    name = "proton-bridge-entrypoint";
    runtimeInputs = [
      bridge
      supervisor
      pass
      pkgs.gnupg
      pkgs.docker-credential-helpers
      pkgs.coreutils
      pkgs.gawk
    ];
    text = ''
      STATE=/state
      SCRATCH=/tmp/bridge
      STATUS_FILE=/status/status.json
      BRIDGE_PLATFORM=${lib.escapeShellArg platform}

      ${builtins.readFile ./assets/entrypoint.sh}
    '';
  };

  imageStream = pkgs.dockerTools.streamLayeredImage {
    name = "localhost/proton-bridge";
    contents = [ pkgs.cacert ];
    # Mount points for --read-only's tmpfs; a passwd entry so gpg and pass
    # find a name and a home for the uid; an os-release, without which
    # Bridge logs an error at every hourly update check.
    extraCommands = ''
      mkdir -p -m 1777 tmp
      mkdir -p run var/tmp etc state status
      echo 'bridge:x:${toString uid}:${toString uid}:Proton Mail Bridge:/tmp/bridge/home:/sbin/nologin' > etc/passwd
      echo 'bridge:x:${toString uid}:' > etc/group
      printf '%s\n' 'NAME=NixOS' 'ID=nixos' 'VERSION_ID="${config.system.nixos.release}"' \
        'PRETTY_NAME="${platform}"' > etc/os-release
    '';
    config = {
      Entrypoint = [ (lib.getExe entrypoint) ];
      Cmd = [ "run" ];
      User = "${toString uid}:${toString uid}";
      Env = [ "SSL_CERT_FILE=${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt" ];
    };
  };
  image = "${imageStream.imageName}:${imageStream.imageTag}";

  # The run options the service and proton-bridge-cli share, so the shell
  # sees exactly the state, user and limits the service does.
  hardening = [
    "--cap-drop=ALL"
    "--read-only"
    "--init"
    # Bridge sizes its sync buffers from HOST memory (up to half of it), not
    # the cgroup's; 2 GiB is its default ceiling. Swap equal to memory: see
    # the --memory-swap trap in modules/apps/AGENTS.md.
    "--memory=3g"
    "--memory-swap=3g"
    "--pids-limit=512"
    "--sysctl=net.ipv6.conf.all.disable_ipv6=1"
    # The supervisor asks Bridge to quit and waits up to 15 s for it.
    "--stop-timeout=25"
  ];
  envFile = config.sops.secrets."proton-bridge-env".path;
  cliArgs = [
    "--user=${toString uid}:${toString uid}"
    "--security-opt=no-new-privileges:true"
    "--volume=${stateDir}:/state"
    "--env-file=${envFile}"
  ]
  ++ hardening;

  owner = "proton-bridge-netns";
  fence = (import (enginePath + "/platform/lib/fence.nix") { inherit pkgs; }).mkOwner {
    name = owner;
    tenants = config.fleet.networkGroups.${owner}.tenants;
    policy = {
      inbound = lib.optional mcp {
        address = litellmIp;
        port = mcpPort;
      };
      members = [
        {
          inherit uid;
          internet = true;
          peers =
            map
              (proto: {
                address = gateway;
                port = 53;
                inherit proto;
              })
              [
                "tcp"
                "udp"
              ];
        }
      ]
      ++ lib.optional mcp { uid = mcpUid; };
    };
  };
  fenceCheck = pkgs.writeShellApplication {
    name = "proton-bridge-fence-check";
    runtimeInputs = [ config.systemd.package ];
    text = ''
      if systemctl is-active --quiet podman-${owner}.service; then
        exec ${lib.getExe fence.load}
      fi
    '';
  };

  imapWatch = pkgs.writeShellApplication {
    name = "proton-bridge-imap-watch";
    runtimeInputs = [
      config.systemd.package
      pkgs.jq
      pkgs.coreutils
    ];
    text = ''
      STATUS_FILE=${statusDir}/status.json
      UNIT=${unit}
      STATE_DIR=/run/proton-bridge-imap-watch

      ${builtins.readFile ./assets/imap-watch.sh}
    '';
  };

  cli = pkgs.writeShellApplication {
    name = "proton-bridge-cli";
    runtimeInputs = [
      config.systemd.package
      pkgs.podman
      pkgs.util-linux # runuser
      pkgs.coreutils
    ];
    text = ''
      UNIT=${unit}
      OPERATOR=${lib.escapeShellArg config.fleet.appsUser.user}
      RUNTIME_DIR=${lib.escapeShellArg config.fleet.appsUser.runtimeDir}
      IMAGE=${lib.escapeShellArg image}
      IMAGE_STREAM=${imageStream}
      RUN_ARGS=(${lib.escapeShellArgs cliArgs})

      ${builtins.readFile ./assets/cli.sh}
    '';
  };
in
{
  options.fleet.modules.proton-bridge = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Proton Mail Bridge, headless: the Proton mailbox as loopback IMAP/SMTP for one client in its namespace.";
    };

    release = {
      version = lib.mkOption {
        type = lib.types.str;
        example = "3.27.2";
        description = ''
          The Bridge release built from nixpkgs' recipe. No default: Proton
          retires old versions server-side at will, so the host keeps it
          current, with its row on System › Updates
          (`fleet.manualPins.proton-bridge`, which the host defines beside it).
        '';
      };
      hash = lib.mkOption {
        type = lib.types.str;
        example = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        description = "SRI hash of the release's source tree (fetchFromGitHub).";
      };
      vendorHash = lib.mkOption {
        type = lib.types.str;
        example = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        description = "SRI hash of the release's Go modules.";
      };
    };

    client = lib.mkOption {
      type = lib.types.nullOr (
        lib.types.submodule {
          options = {
            name = lib.mkOption {
              type = lib.types.str;
              description = "The client's container, and the alias the gateway dials it by on the bridge.";
            };
            uid = lib.mkOption {
              type = lib.types.int;
              description = "The container uid the fence lets send nothing but replies.";
            };
            port = lib.mkOption {
              type = lib.types.port;
              description = "The client's port: the fence's one opening, for the gateway's fixed address.";
            };
          };
        }
      );
      default = null;
      description = ''
        The one program that shares Bridge's network namespace (an MCP server
        the host runs). Null: none, and the fence admits nothing from outside.
        The host defines the client's container (`join` the namespace owner)
        and gives its unit `clientService`.
      '';
    };

    clientService = lib.mkOption {
      type = lib.types.attrsOf lib.types.anything;
      readOnly = true;
      internal = true;
      description = "What the client's unit takes from the fence: ordered after the namespace owner and the fence, stopped and started with Bridge.";
    };
  };

  config = lib.mkIf cfg.enable {
    fleet.modules.proton-bridge.clientService = fence.tenantService // {
      partOf = fence.tenantService.partOf ++ [ unit ];
      wantedBy = fence.tenantService.wantedBy ++ [ unit ];
    };

    # Mail content: the log viewer never lists Proton containers or stacks.
    fleet.daedalus.viewer.privatePrefixes = [ "proton" ];
    fleet.daedalus.metricInputs = {
      "communications.proton.metrics" = "PROTON_METRICS";
      "communications.proton.loki" = "PROTON_LOGS";
    };
    # The release's row on System › Updates (fleet.manualPins.proton-bridge)
    # is the host's, beside the three values it names: its file is where a
    # bump is made.

    fleet.bridgeSubnets.${network} = subnet;
    # With a client: litellm reaches it by its name, from the one address the
    # fence admits.
    fleet.networkRuns = {
      proton-bridge.attachments = [ ];
      ${owner}.attachments = [ (if mcp then "${network}:alias=${cfg.client.name}" else network) ];
    }
    // lib.optionalAttrs (mcp && config.fleet.modules.litellm.enable) {
      litellm.attachments = [ "${network}:ip=${litellmIp}" ];
    };

    fleet.statePaths = {
      ${stateDir} = {
        inherit uid;
        mode = "0700";
      };
      # The status names subjects and senders, so only the operator reads it
      # (the controller runs as the operator, who is in the apps' group):
      # group = the apps' (container gid 0), setgid so the supervisor's files take
      # that group, and the supervisor writes them 0640. Never a password.
      ${statusDir} = {
        inherit uid;
        gid = 0;
        mode = "2750";
      };
    };

    # The Communications page (its Proton Mail tab): the status file, and the
    # version for its gap to upstream.
    fleet.dashboard.proton-bridge.env = {
      PROTON_BRIDGE_STATUS_FILE = "${statusDir}/status.json";
      PROTON_BRIDGE_VERSION = bridgeVersion;
    };

    fleet.logStacks.proton-bridge = [
      "proton-bridge"
      owner
    ];
    fleet.manualPins.${owner} = {
      version = pkgs.catatonit.version;
      upstream = "openSUSE/catatonit";
      containers = [ owner ];
      note = "Idle network namespace owner. Catatonit follows the nixpkgs pin.";
    };

    # BRIDGE_VAULT_KEY. A changed key resets the vault (AGENTS.md).
    sops.secrets."proton-bridge-env" =
      (mkDotenvSecret (config.fleet.site.moduleVault + "/proton-bridge/env.sops"))
      // {
        restartUnits = [ unit ];
      };

    virtualisation.oci-containers.containers.proton-bridge = mkRootlessContainer {
      join = owner;
      inherit image imageStream;
      user = "${toString uid}:${toString uid}";
      volumes = [
        "${stateDir}:/state"
        "${statusDir}:/status"
      ];
      environmentFiles = [ envFile ];
      extraOptions = lib.filter (arg: !(lib.hasPrefix "--sysctl=net.ipv6." arg)) hardening;
    };

    virtualisation.oci-containers.containers.${owner} = mkRootlessContainer (
      fence.container
      // {
        namespaceKind = "pod";
        extraOptions = fence.container.extraOptions ++ [ "--sysctl=net.ipv6.conf.all.disable_ipv6=1" ];
      }
    );
    systemd.services."podman-${owner}" = fence.ownerService;
    systemd.services.podman-proton-bridge = fence.tenantService;

    systemd.services.proton-bridge-fence-check = {
      description = "Re-check the Proton Bridge network fence";
      after = [
        "podman-rootless-ready.service"
        "linger-users.service"
        unit
      ];
      path = [ "/run/wrappers" ]; # newuidmap for `podman unshare`
      serviceConfig = {
        Type = "oneshot";
        User = config.fleet.appsUser.user;
        Group = config.fleet.appsUser.group;
        Environment = "XDG_RUNTIME_DIR=${config.fleet.appsUser.runtimeDir}";
        ExecStart = lib.getExe fenceCheck;
      };
    };
    systemd.timers.proton-bridge-fence-check = {
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnBootSec = "3min";
        OnUnitActiveSec = "1min";
        AccuracySec = "5s";
      };
    };
    fleet.monitoredJobs.proton-bridge-fence-check = { };

    # Bridge's IMAP listener can stop answering LOGIN while everything else
    # about it looks alive, and no unit fails. assets/imap-watch.sh restarts it.
    systemd.services.proton-bridge-imap-watch = {
      description = "Restart Proton Bridge when its IMAP stops answering logins";
      after = [ unit ];
      serviceConfig = {
        Type = "oneshot";
        RuntimeDirectory = "proton-bridge-imap-watch";
        RuntimeDirectoryPreserve = true;
        ExecStart = lib.getExe imapWatch;
      };
    };
    systemd.timers.proton-bridge-imap-watch = {
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnBootSec = "10min";
        OnUnitActiveSec = "5min";
        AccuracySec = "30s";
      };
    };
    fleet.monitoredJobs.proton-bridge-imap-watch = { };

    environment.systemPackages = [ cli ];
  };
}
