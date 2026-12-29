# A restart that a program holds up: systemd forces it at the limit platform/upgrade-guard sets.
{
  pkgs,
  # An evaluated host: the limit under test is the one it has.
  host,
}:
let
  inherit (pkgs) lib;
  sleep = "${pkgs.coreutils}/bin/sleep";
  limit = host.config.systemd.targets.reboot.unitConfig.JobTimeoutSec or "none";
  ask = "systemctl reboot || systemctl reboot --force";
in
assert lib.assertMsg (limit == "5min") "a restart that hangs is forced after: ${limit}";
assert lib.assertMsg (lib.hasInfix "  ${ask}\n" (
  builtins.readFile ../platform/upgrade-guard/selfcheck.sh
)) "selfcheck.sh asks for its restart in another way than this test";
pkgs.testers.runNixOSTest {
  name = "hung-restart";
  nodes.home = {
    virtualisation.memorySize = 1024;
    systemd.services = {
      # It never stops.
      hangs.serviceConfig = {
        ExecStart = "${sleep} infinity";
        ExecStop = "${sleep} infinity";
        TimeoutStopSec = "infinity";
      };
      # It takes half the limit, and then it is done.
      slow.serviceConfig = {
        ExecStart = "${sleep} infinity";
        ExecStop = "${sleep} 30";
        ExecStopPost = "${pkgs.coreutils}/bin/touch /var/lib/slow-was-done";
      };
      asks = {
        serviceConfig.Type = "oneshot";
        script = ask;
      };
    };
    # A minute here for the five of a real server.
    specialisation.limited.configuration.systemd.targets.reboot.unitConfig.JobTimeoutSec = "60s";
  };
  testScript = builtins.readFile ./hung-restart-vm.py;
}
