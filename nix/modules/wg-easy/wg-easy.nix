# wg-easy — WireGuard server + admin web UI. Sign-in, passwords and the control
# plane's way to its API: AGENTS.md beside this file.
#
# Ports:
#   - 51820/udp — WireGuard protocol. Host-firewall-opened
#     (fleet.directIngress below); reach via fleet.wanHost:51820, which pi-hole
#     also answers with the LAN address — so a profile generated once works
#     both at home (straight to the box) and away, with no second endpoint.
#   - 51821/tcp — admin web UI; bridge-routed via traefik (no host port).
#
# Caps + sysctls:
#   - NET_ADMIN: lets wg-easy create wg0 inside the container's netns.
#   - NET_RAW: raw sockets for netfilter state queries (iptables-legacy with
#     NET_ADMIN alone returned "Permission denied").
#   - net.ipv4.ip_forward: routing between wg0 and the container's eth0.
#   - net.ipv4.conf.all.src_valid_mark: WireGuard mark-based routing.
#
# `SYS_MODULE` is NOT needed — the wireguard kernel module is loaded
# on the host (boot.kernelModules below); container just needs
# /lib/modules read-only to find it.
#
# The host brings:
#   fleet.modules.wg-easy.enable       the switch (default off, as every catalog module)
#   site/vault/modules/wg-easy/env.sops  INIT_USERNAME, INIT_PASSWORD (first-init admin,
#                                      and the control plane's API account)
#   fleet.images.wg-easy               the digest-pinned image
# The tunnel's public address is `fleet.wanHost`; the port (51820/udp) must be
# forwarded to the box by the router.

{
  config,
  lib,
  pkgs,
  mkRootlessContainer,
  mkDotenvSecret,
  pinnedImage,
  ...
}:

let
  cfg = config.fleet.modules.wg-easy;
  clientDns = "10.8.0.1";
  # The control plane is on this box (its container exists): it gets the API
  # path (AGENTS.md).
  controlPlane = config.fleet.modules.daedalus.enable && config.fleet.modules.apps.enable;
  inherit (config.fleet.webApps.wg-easy) hostname;

  # The container's /etc/alternatives (see AGENTS.md): each iptables name
  # points at the image's own nf_tables binary. Links into the container's
  # filesystem, resolved there.
  nftAlternatives = pkgs.runCommand "wg-easy-iptables-nft" { } ''
    mkdir $out
    for t in iptables ip6tables; do
      ln -s /usr/sbin/$t-nft $out/$t
      ln -s /usr/sbin/$t-nft-restore $out/$t-restore
      ln -s /usr/sbin/$t-nft-save $out/$t-save
    done
  '';
in
{
  options.fleet.modules.wg-easy = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "wg-easy — WireGuard server and admin UI.";
    };

    forwardClientDns = lib.mkEnableOption "forwarding tunnel gateway DNS to the host resolver over UDP and TCP";

    tunnelHostPorts = lib.mkOption {
      type = lib.types.listOf (
        lib.types.submodule {
          options = {
            port = lib.mkOption {
              type = lib.types.port;
              description = "The host port.";
            };
            proto = lib.mkOption {
              type = lib.types.enum [
                "tcp"
                "udp"
              ];
              default = "tcp";
              description = "Its protocol.";
            };
          };
        }
      );
      default = [ ];
      example = [ { port = 22; } ];
      description = ''
        Host ports a peer on the tunnel reaches at the LAN address although
        the router does not forward them — the same DNAT the forwarded ports
        get (see `wg-easy-host-ports` in the module). For a service a peer
        should find at the one address it uses at home: sshd, the
        controller's link. Whoever needs the port adds it; empty by default.
        Only read while the module is on.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    # The tunnel needs only its key: it lets a person in by itself.
    fleet.doors.apps.wg-easy.entry = true;
    fleet.doors.units = lib.mkIf cfg.wayIn.enable [ "way-in.service" ];

    fleet.daedalus.metricInputs = {
      "network.wireguard.metrics" = "INBOUND";
      "network.wireguard.loki" = "DDNS_LOGS";
    };
    # INIT_USERNAME + INIT_PASSWORD, decrypted to /run/secrets/wg-easy-env
    # at activation from the host's `site/vault/modules/wg-easy/env.sops`.
    sops.secrets."wg-easy-env" = mkDotenvSecret (config.fleet.site.moduleVault + "/wg-easy/env.sops");

    # Pocket ID client — id `wg-easy`, secret generated on the box, rendered
    # into the container as the OAUTH_OIDC_* pair. PKCE stays on (default):
    # wg-easy sends S256. No `logo` here: the sync falls back to
    # `wg-easy.png` in the host's fleet.sso.logoDir, when it has one.
    fleet.ssoClients.wg-easy = {
      displayName = "WireGuard";
      description = "VPN — peers + profiles";
      launchURL = "https://${hostname}";
      callbackURLs = [
        "https://${hostname}/api/auth/oidc/callback"
        "https://${hostname}/api/auth/oidc/link"
      ];
      logoutCallbackURLs = [ "https://${hostname}/login" ];
      consumers = [ "wg-easy" ];
      consumerEnv = {
        id = "OAUTH_OIDC_CLIENT_ID";
        secret = "OAUTH_OIDC_CLIENT_SECRET";
      };
    };

    # `traefik` first and eth0: the tunnel's egress (AGENTS.md).
    fleet.homeRuns = [ "wg-easy" ];
    fleet.networkRuns.wg-easy.attachments = [ "traefik" ] ++ lib.optional controlPlane "wg-easy-api";
    fleet.internalBridges = lib.optional controlPlane "wg-easy-api";

    fleet.webApps.wg-easy = {
      serviceName = "wg-easy";
      port = 51821;
      metrics = {
        enable = true;
        path = "/metrics/prometheus";
      };
    };

    # The password paths, refused at traefik (AGENTS.md): a router beside
    # the webApp's, on every name and entrypoint it answers, whose one
    # middleware allows no source address at all — a 403 from traefik, and
    # `noop@internal` behind it so nothing it matches could reach wg-easy
    # even if the middleware went. Explicit priority, so it outranks the
    # app's `Host(...)` router whatever the rule lengths.
    fleet.traefikRawRules."wg-easy-deny.yml" =
      let
        w = config.fleet.webApps.wg-easy;
        hosts = lib.concatMapStringsSep " || " (h: "Host(`${h}`)") ([ w.hostname ] ++ w.aliases);
        router = entry: {
          entryPoints = [ entry ];
          rule = "(${hosts}) && (PathRegexp(`(?i)^/+api/+auth/+password`) || HeaderRegexp(`Authorization`, `(?i)^basic`))";
          priority = 10000;
          middlewares = [ "wg-easy-deny@file" ];
          service = "noop@internal";
        };
      in
      builtins.toJSON {
        http = {
          # No client is 255.255.255.255: every request is refused.
          middlewares.wg-easy-deny.ipAllowList.sourceRange = [ "255.255.255.255/32" ];
          routers = {
            wg-easy-deny-rtr = router "websecure" // {
              tls.options = "tls-opts@file";
            };
          }
          // lib.optionalAttrs w.exposeRemotely { wg-easy-deny-cf-rtr = router "cfweb"; };
        };
      };

    # A gluetun tunnel (platform/lib/gluetun-lib.nix) adds the same modules;
    # NixOS merges the lists.
    # nf_tables and the iptables-nft pieces the hooks use (nat chains,
    # MASQUERADE, DNAT): loaded up front rather than left to autoload from
    # inside a user namespace. Never the legacy iptable_*: 6.18 has none.
    boot.kernelModules = [
      "wireguard"
      "nf_tables"
      "nft_compat"
      "nft_chain_nat"
      "xt_MASQUERADE"
      "xt_nat"
    ];

    # The router forwards this port to the box — see fleet.directIngress. The
    # tunnel carries HTTP only, and WireGuard is UDP.
    fleet.directIngress.wireguard = {
      openFirewall = true;
      port = config.fleet.allocations.hostPort "wg-easy" "udp" 51820;
      note = "A WireGuard socket does not answer an unauthenticated packet at all, which is the entire reason a forwarded port is acceptable here.";
    };

    # ── host ports, at the LAN address, over the tunnel ───────────────────
    #
    # A peer at home types the LAN address (the WAN host resolves to it
    # through pi-hole), and so does a peer on the tunnel — but inside this
    # container's rootless netns the LAN address is the netns ITSELF (pasta
    # copies the host's address in), so a connection to it reaches only what
    # is published inside the netns: the bridge ports (80/443) answer, and a
    # port published on the host by its own pasta instance (a game server
    # kept off the bridge for its client addresses) is refused, as is a
    # service on the host itself (sshd). The host is `fleet.podman.hostAlias`
    # here, pasta's alias for it.
    #
    # So every port the router forwards (fleet.directIngress — the ones meant
    # to be reached from anywhere), and every `tunnelHostPorts` entry (a host
    # port a peer should find at the LAN address without the router
    # forwarding it), that the netns does NOT already serve is DNATed from
    # the LAN address to that alias, as with client DNS forwarding for
    # 10.8.0.1:53. A port a bridge member publishes is served in the netns by
    # rootlessport and already works; it is left alone rather than rerouted.
    # pasta dials the host from the host itself, so the connection arrives on
    # loopback: a port the firewall opens on the LAN interface only is
    # reached all the same. Converged after every container start; `-C`
    # first, so a re-run adds nothing twice (a port dropped from the set
    # keeps its rule until the container restarts).
    systemd.services.wg-easy-host-ports =
      let
        bridgePublished = lib.concatLists (
          lib.mapAttrsToList (
            n: c: if (config.fleet.networkPlan.${n}.attachments or [ ]) != [ ] then c.ports else [ ]
          ) config.virtualisation.oci-containers.containers
        );
        # `[ip:]host:container[/proto]`, tcp when the proto is left out.
        publishes =
          i: p:
          let
            m = builtins.match "(.*:)?([0-9]+):[0-9]+(/(tcp|udp))?" p;
          in
          m != null
          && builtins.elemAt m 1 == toString i.port
          && (if builtins.elemAt m 3 == null then "tcp" else builtins.elemAt m 3) == i.proto;
        wanted = lib.unique (
          map (i: { inherit (i) port proto; }) (
            lib.attrValues config.fleet.directIngress ++ cfg.tunnelHostPorts
          )
        );
        ports = lib.filter (
          i:
          !(i.port == config.fleet.directIngress.wireguard.port && i.proto == "udp")
          && !lib.any (publishes i) bridgePublished
        ) wanted;
        rule =
          i:
          "-d ${config.fleet.lanIp}/32 -i wg0 -p ${i.proto} -m ${i.proto} --dport ${toString i.port} -j DNAT --to-destination ${config.fleet.podman.hostAlias}:${toString i.port}";
      in
      lib.mkIf (cfg.forwardClientDns || ports != [ ]) {
        description = "Reach host ports at the LAN address from the WireGuard tunnel";
        after = [ "podman-wg-easy.service" ];
        partOf = [ "podman-wg-easy.service" ];
        wantedBy = [
          "podman-wg-easy.service"
          "multi-user.target"
        ];
        path = [
          pkgs.podman
          pkgs.util-linux
          pkgs.coreutils
        ];
        serviceConfig = {
          Type = "oneshot";
          RemainAfterExit = true;
        };
        script = ''
          set -euo pipefail
          runInTunnel() {
            setpriv --reuid=${config.fleet.appsUser.user} --regid=${config.fleet.appsUser.group} --init-groups --inh-caps=-all \
              env HOME=${config.fleet.appsUser.home} XDG_RUNTIME_DIR=${config.fleet.appsUser.runtimeDir} \
              podman exec "$@"
          }
          wg() {
            runInTunnel wg-easy iptables-nft -t nat "$@"
          }
          for _ in $(seq 1 30); do
            wg -S PREROUTING > /dev/null 2>&1 && break
            sleep 2
          done
          ${lib.concatMapStrings (i: ''
            wg -C PREROUTING ${rule i} 2>/dev/null || wg -A PREROUTING ${rule i}
          '') ports}
          ${lib.optionalString cfg.forwardClientDns ''
            runInTunnel -i wg-easy sh -s -- ${clientDns} ${config.fleet.podman.hostAlias} < ${./client-dns.sh}
          ''}
          echo "tunnel reaches ${
            lib.concatMapStringsSep ", " (i: "${toString i.port}/${i.proto}") ports
          } at ${config.fleet.lanIp}"
        '';
      };

    fleet.statePaths = {
      # Non-traversable parent closes the world-readable window if wg-easy
      # rewrites its db loosely; container root maps to the operator, so the
      # bind mount still works.
      "${config.fleet.stateRoot}/wg-easy".mode = "0700";
      # wg-easy writes wg-easy.db (server private key + client configs/PSKs)
      # world-readable (0644). state-paths re-tightens it to 0600 at boot —
      # a private key has no business being world-readable, even on a
      # single-user box. (tmpfiles can't do this: it silently skips rules
      # under the operator-owned /home prefix. `f` pre-creates the file
      # empty if missing, which SQLite treats as a valid empty DB.)
      "${config.fleet.stateRoot}/wg-easy/wg-easy.db" = {
        type = "f";
        mode = "0600";
      };
    };

    virtualisation.oci-containers.containers.wg-easy = mkRootlessContainer {
      image = pinnedImage "wg-easy" "ghcr.io/wg-easy/wg-easy";

      ports = [
        "${toString (config.fleet.allocations.hostPort "wg-easy" "udp" 51820)}:51820/udp"
      ];

      volumes = [
        "${config.fleet.stateRoot}/wg-easy:/etc/wireguard"
        # NixOS keeps kernel modules under /run/booted-system, not
        # /lib/modules. Belt-and-suspenders bind (the module is loaded).
        "/run/booted-system/kernel-modules/lib/modules:/lib/modules:ro"
        # iptables = iptables-nft inside the container (AGENTS.md).
        "${nftAlternatives}:/etc/alternatives:ro"
      ];

      environment = {
        INIT_ENABLED = "true";
        INIT_HOST = config.fleet.wanHost;
        INIT_PORT = "51820";
        # Client DNS must be the wg0 address (10.8.0.1), NOT a host IP:
        # - the LAN address is unreachable from the container netns (pasta
        #   copies the host IP into the namespace; port 53 has no netns
        #   listener, so queries die with "connection refused").
        # - 169.254.1.2 (pasta host alias) IS reachable from the netns,
        #   but clients never send it through the tunnel: 169.254/16 is
        #   link-local and stays pinned to the physical interface on
        #   macOS/iOS, beating the tunnel /1 routes.
        # forwardClientDns makes the gateway reach the host resolver.
        # Existing matching PostUp rules are accepted without duplication.
        INIT_DNS = clientDns;
        DISABLE_IPV6 = "true";

        # Pocket ID SSO — see AGENTS.md. Client id/secret arrive via the
        # ssoClients consumer env file; everything non-secret is here.
        # X-Forwarded-Host/-For are honoured only from these (15.5+): traefik's
        # pinned bridge, the same trust pocket-id's TRUST_PROXY grants.
        TRUSTED_PROXIES = config.fleet.bridgeSubnets.traefik;
        OAUTH_PROVIDERS = "oidc";
        OAUTH_OIDC_SERVER = config.fleet.sso.issuerUrl;
        OAUTH_OIDC_NAME = "Pocket ID";
        OAUTH_AUTO_REGISTER = "true";
        OAUTH_AUTO_LAUNCH = "oidc";
        # The control plane's Basic auth needs it (AGENTS.md).
        DISABLE_PASSWORD_AUTH = "false";
      };

      # INIT_USERNAME + INIT_PASSWORD (first-init admin credentials; inert
      # once wg-easy.db exists). The OIDC client pair is appended by
      # the identity provider's client sync (pocket-id/clients.nix) via
      # `consumers` above.
      environmentFiles = [
        config.sops.secrets."wg-easy-env".path
      ];

      extraOptions = [
        "--cap-add=NET_ADMIN"
        "--cap-add=NET_RAW"
        "--sysctl=net.ipv4.ip_forward=1"
        "--sysctl=net.ipv4.conf.all.src_valid_mark=1"
      ];
    };
  };
}
