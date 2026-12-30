# way-in on two virtual computers: `home` has the apps' doors as stand-ins (one
# holds the VPN's port as wg-easy does), `away` has a VPN profile and an SSH
# key. What fails at each step has its way back here.
{ pkgs }:
let
  door = holds: {
    wantedBy = [ "multi-user.target" ];
    serviceConfig.ExecStart =
      if holds then
        "${pkgs.socat}/bin/socat -u UDP4-RECV:51820 OPEN:/dev/null"
      else
        "${pkgs.coreutils}/bin/sleep infinity";
  };
in
pkgs.testers.runNixOSTest {
  name = "way-in";
  nodes.home = {
    imports = [ ./way-in.nix ];
    fleet.modules.wg-easy.wayIn = {
      enable = true;
      settings = {
        WG_CONF = "/srv/vpn/wg0.conf";
        LOCKFILE = "/run/rebuild.lock";
        MAIL_FROM = "";
        MAIL_TO = "";
        HOST = "home";
        ADDRESS = "root@10.50.0.2";
        ENTRY_UNITS = "podman-wg-easy.service podman-tunnel.service podman-proxy.service";
        SPARE_AFTER = 6;
        REBOOT_AFTER = 30;
        DEFER_MAX = 600;
        EVERY = 2;
      };
    };
    services.openssh.enable = true;
    networking.firewall.allowedUDPPorts = [ 51820 ];
    networking.firewall.checkReversePath = "strict";
    networking.interfaces.lo.ipv4.addresses = [
      {
        address = "10.50.0.2";
        prefixLength = 32;
      }
    ];
    systemd.services = {
      podman-wg-easy = door true;
      podman-tunnel = door false;
      podman-proxy = door false;
      ddclient.serviceConfig = {
        Type = "oneshot";
        ExecStart = "${pkgs.coreutils}/bin/touch /run/name-updated";
      };
    };
    systemd.timers.ddclient = {
      wantedBy = [ "timers.target" ];
      timerConfig.OnCalendar = "yearly";
    };
    environment.systemPackages = [ pkgs.wireguard-tools ];
  };
  nodes.away = {
    boot.kernelModules = [ "wireguard" ];
    environment.systemPackages = [ pkgs.wireguard-tools ];
  };
  testScript = ''
    start_all()
    entry = ["podman-wg-easy", "podman-tunnel", "podman-proxy"]
    doors = " ".join(entry)
    ssh = "timeout 8 ssh -o StrictHostKeyChecking=no -o ConnectTimeout=5 root@{} hostname"

    def boot_id():
        return home.succeed("cat /proc/sys/kernel/random/boot_id")

    def comes_in():
        away.wait_until_succeeds(ssh.format("10.8.0.1"), timeout=60)

    def comes_back(before):
        home.wait_for_shutdown()
        home.start()
        home.wait_for_unit("multi-user.target")
        assert boot_id() != before
        home.succeed(f"systemctl is-active {doors}")

    home.wait_for_unit("multi-user.target")
    away.wait_for_unit("multi-user.target")
    server = home.succeed("wg genkey").strip()
    client = away.succeed("wg genkey | tee /root/key").strip()
    server_pub = home.succeed(f"echo {server} | wg pubkey").strip()
    client_pub = away.succeed(f"echo {client} | wg pubkey").strip()
    away.succeed("ssh-keygen -q -t ed25519 -N ''' -f /root/.ssh/id_ed25519")
    key = away.succeed("cat /root/.ssh/id_ed25519.pub").strip()
    home.succeed("mkdir -p /srv/vpn /root/.ssh && chmod 700 /root/.ssh", f"echo '{key}' > /root/.ssh/authorized_keys")
    home_ip = home.succeed("ip -4 -o a show eth1 | awk '{print $4}' | cut -d/ -f1 | head -1").strip()
    away.succeed(
        "ip link add vpn type wireguard && ip a add 10.8.0.2/24 dev vpn",
        f"wg set vpn private-key /root/key peer {server_pub} allowed-ips 10.8.0.1/32,10.50.0.2/32 endpoint {home_ip}:51820 persistent-keepalive 3",
        "ip link set vpn up && ip route add 10.50.0.2/32 dev vpn",
    )

    with subtest("no keys were ever kept: it says so, keeps watching, and still restarts the server"):
        before = boot_id()
        home.succeed(f"systemctl stop {doors}")
        home.wait_until_succeeds("journalctl -b -u way-in | grep -q 'no VPN keys were kept'", timeout=30)
        comes_back(before)
        home.succeed("rm /var/lib/way-in/restarted")

    home.succeed(
        f"printf '# Server\\n[Interface]\\nPrivateKey = {server}\\nAddress = 10.8.0.1/24\\nListenPort = 51820\\nMTU = 1420\\nPostUp = false; true;\\n\\n# Client: one\\n[Peer]\\nPublicKey = {client_pub}\\nAllowedIPs = 10.8.0.2/32\\n' > /srv/vpn/wg0.conf",
    )
    home.wait_until_succeeds("test -s /var/lib/way-in/wg.conf", timeout=20)

    with subtest("while the app answers, the spare stays out of its way"):
        home.sleep(10)
        home.fail("ip link show way-in")
        away.fail(ssh.format("10.8.0.1"))

    with subtest("the kept keys are root's alone, without the app's hooks"):
        home.succeed("test $(stat -c %a%u /var/lib/way-in/wg.conf) = 6000")
        home.fail("grep -q PostUp /var/lib/way-in/wg.conf")

    with subtest("a file of the app cut in half does not replace the kept keys"):
        home.succeed("cp /srv/vpn/wg0.conf /root/whole; head -3 /root/whole > /srv/vpn/wg0.conf")
        home.sleep(5)
        home.succeed("grep -q PublicKey /var/lib/way-in/wg.conf", "cp /root/whole /srv/vpn/wg0.conf")

    with subtest("all apps and timers stopped, their files gone; SSH through the VPN works"):
        home.succeed(f"way-in hold 60; systemctl stop {doors} '*.timer'; rm -r /srv/vpn")
        comes_in()
        away.succeed(ssh.format("10.50.0.2"))
        home.wait_until_succeeds("test -e /run/name-updated", timeout=30)

    with subtest("way-in itself is killed: the way in stays open, and it watches again"):
        home.succeed("systemctl kill -s KILL way-in")
        comes_in()
        home.wait_until_succeeds("way-in status | grep -qx 'way-in: watching'", timeout=30)

    with subtest("the app comes back and gets its port"):
        home.succeed("systemctl start podman-wg-easy")
        home.fail("ip link show way-in")
        home.sleep(8)
        home.succeed("systemctl is-active podman-wg-easy && test $(systemctl show -p NRestarts --value podman-wg-easy) = 0")
        home.fail("ip link show way-in")

    with subtest("the app takes its port back and dies at once: the spare answers again"):
        home.succeed("systemctl stop podman-wg-easy")
        comes_in()
        home.succeed("systemctl start podman-wg-easy && systemctl kill -s KILL podman-wg-easy")
        home.fail("systemctl is-active podman-wg-easy")
        comes_in()

    with subtest("the spare fails half way: nothing of it is left, and it is tried again"):
        home.succeed(
            "systemctl start podman-wg-easy",
            "cp /var/lib/way-in/address /root/address; echo nonsense > /var/lib/way-in/address",
            "systemctl stop podman-wg-easy",
        )
        home.sleep(12)
        home.fail("ip link show way-in")
        home.succeed("systemctl is-active way-in", "cp /root/address /var/lib/way-in/address")
        comes_in()

    with subtest("any one door open: no restart"):
        before = boot_id()
        home.succeed(f"systemctl start {doors}", "rm -f /run/way-in/hold")
        for open_door in entry:
            home.succeed(f"systemctl start {open_door}")
            home.succeed("systemctl stop " + " ".join(d for d in entry if d != open_door))
            home.sleep(40)
            assert boot_id() == before, f"it restarted with {open_door} open"

    with subtest("a hold, a rebuild and a person at work each keep the server on"):
        home.succeed(f"way-in hold 5; systemctl stop {doors}")
        home.sleep(40)
        assert boot_id() == before
        home.succeed("ip link show way-in")
        home.succeed("systemd-run --unit=rebuild flock /run/rebuild.lock $(command -v sleep) infinity")
        home.wait_until_succeeds("! flock -n /run/rebuild.lock true")
        home.succeed("systemctl is-active rebuild")
        home.succeed("rm /run/way-in/hold")
        home.sleep(10)
        assert boot_id() == before
        away.succeed("systemd-run --unit=person ssh -o StrictHostKeyChecking=no root@10.8.0.1 sleep infinity")
        home.wait_until_succeeds("ss -Htn state established 'sport = :22' | grep -q .", timeout=30)
        home.succeed("systemctl stop rebuild")
        home.sleep(10)
        assert boot_id() == before

    with subtest("nobody at work, all doors shut: it restarts by itself and all is back"):
        away.succeed("systemctl stop person")
        comes_back(before)

    with subtest("it does not restart twice in a day"):
        before = boot_id()
        home.succeed(f"systemctl stop {doors}")
        home.wait_until_succeeds("journalctl -b -u way-in | grep -q 'not trying again today'", timeout=90)
        home.sleep(10)
        assert boot_id() == before
        comes_in()
  '';
}
