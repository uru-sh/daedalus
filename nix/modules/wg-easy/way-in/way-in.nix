# way-in — a way into this server that no app can take away.
#
# Once a failed maintenance script left every app stopped for two days with
# nobody at home. Linux and sshd were fine the whole time, but the VPN is an app
# (wg-easy), the Cloudflare tunnel is an app, the timer that keeps the public
# name on the home's address was stopped, and so was the nightly restart that
# would have healed it.
#
# So the system itself, with no container and nothing from the apps' disk:
#   1. When nothing answers the VPN's port for 2 minutes, it answers there with
#      the VPN's own keys and devices: the profiles people have and the port
#      the router forwards keep working, with SSH at the LAN address.
#   2. Keeps the public name current while ddclient's timer is stopped.
#   3. When every app that lets a person in is down for 20 minutes, it restarts
#      the server, at most once a day. Somebody on SSH or a rebuild holds it
#      off, for 6 hours at most; `sudo way-in hold MINUTES` too.
#   4. Mails when it does 1 or 3.
#
# One long-running service, not a timer: a timer is stopped with the others.
# `sudo way-in status` says what it sees. Off until the host sets
# `fleet.modules.wg-easy.wayIn.enable`. The test is vm.nix, which imports this
# file alone: name no other option outside a default.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.fleet.modules.wg-easy.wayIn;
  wayIn = pkgs.writeShellApplication {
    name = "way-in";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.diffutils
      pkgs.gnugrep
      pkgs.gnused
      pkgs.iproute2
      pkgs.msmtp
      pkgs.systemd
      pkgs.util-linux
      pkgs.wireguard-tools
    ];
    # The state variables are read by the body; `a && b || c` is meant.
    excludeShellChecks = [
      "SC2015"
      "SC2034"
    ];
    text =
      lib.concatStrings (
        lib.mapAttrsToList (n: v: "${n}=${lib.escapeShellArg (toString v)}\n") cfg.settings
      )
      + builtins.readFile ./way-in.sh;
  };
in
{
  options.fleet.modules.wg-easy.wayIn = {
    enable = lib.mkEnableOption ''
      a way into the server that no app can take away: the system answers on the
      VPN's port with the VPN's own keys while wg-easy is down, and restarts the
      server when every app that lets a person in has been down for 20 minutes
    '';
    settings = lib.mkOption {
      type = lib.types.attrsOf (lib.types.either lib.types.str lib.types.int);
      description = "What way-in.sh reads. The defaults come from the host's other settings; the test sets shorter times.";
    };
  };

  config = lib.mkIf cfg.enable {
    fleet.modules.wg-easy.wayIn.settings = lib.mapAttrs (_: lib.mkDefault) {
      WG_CONF = "${config.fleet.stateRoot}/wg-easy/wg0.conf";
      LOCKFILE = config.fleet.rebuildLock;
      MAIL_FROM = config.fleet.mail.sender;
      MAIL_TO = config.fleet.mail.alertTo;
      HOST = config.networking.hostName;
      ADDRESS = "${config.fleet.operator.user}@${config.fleet.lanIp}";
      PORT = 51820;
      IFACE = "way-in";
      KEEP = "/var/lib/way-in";
      RUN = "/run/way-in";
      VPN_UNIT = "podman-wg-easy.service";
      # This app first, then every other that lets a person in by itself.
      ENTRY_UNITS = lib.concatMapStringsSep " " (app: "podman-${app}.service") (
        [ "wg-easy" ]
        ++ lib.attrNames (
          lib.filterAttrs (name: app: app.entry && name != "wg-easy") config.fleet.doors.apps
        )
      );
      SPARE_AFTER = 120;
      REBOOT_AFTER = 1200;
      REBOOT_EVERY = 86400;
      DEFER_MAX = 21600;
      EVERY = 15;
    };

    # With the app off there are no keys to answer with, and "all are down" may
    # always be true. The test has no such switch.
    assertions = [
      {
        assertion = config.fleet.modules.wg-easy.enable or true;
        message = "fleet.modules.wg-easy.wayIn answers with this app's keys: switch the app on, too.";
      }
    ];

    boot.kernelModules = [ "wireguard" ];
    environment.systemPackages = [ wayIn ];

    systemd.services.way-in = {
      description = "A way into the server that no app can take away";
      wantedBy = [ "multi-user.target" ];
      after = [ "network.target" ];
      startLimitIntervalSec = 0;
      serviceConfig = {
        ExecStart = lib.getExe wayIn;
        Restart = "always";
        RestartSec = 10;
        OOMScoreAdjust = -900;
      };
    };

    # Wanted by the VPN app's unit, not written into it: every start of the
    # app gets the port back first, and this module never restarts the app.
    systemd.services.way-in-yield = {
      description = "Give the VPN app its port back";
      wantedBy = [ cfg.settings.VPN_UNIT ];
      before = [ cfg.settings.VPN_UNIT ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = "${lib.getExe wayIn} yield";
      };
    };
  };
}
