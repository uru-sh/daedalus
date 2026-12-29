import time

LIMITED = "/run/current-system/specialisation/limited/bin/switch-to-configuration test"
BOOT_ID = "cat /proc/sys/kernel/random/boot_id"
PIDS = "systemctl show -p MainPID --value hangs slow | paste -sd ' '"


def gone_after(limit: int) -> int:
    """Seconds until the computer restarts."""
    start = time.time()
    while time.time() - start < limit:
        if home.process is None or home.process.poll() is not None:
            home.wait_for_shutdown()
            return int(time.time() - start)
        time.sleep(1)
    raise Exception(f"still there after {limit} s")


home.start()
home.wait_for_unit("multi-user.target")
home.succeed("systemctl start hangs slow")

with subtest("the limit arrives with a switch, and nothing restarts"):
    before = home.succeed(BOOT_ID, PIDS)
    home.succeed(LIMITED)
    limit = home.succeed("systemctl show -p JobTimeoutUSec,JobTimeoutAction reboot.target")
    assert "JobTimeoutUSec=1min" in limit and "JobTimeoutAction=reboot-force" in limit, limit
    assert home.succeed("systemctl list-jobs --no-legend") == ""
    assert home.succeed(BOOT_ID, PIDS) == before

with subtest("a program that never stops: the restart is forced at the limit"):
    home.succeed("systemctl stop slow; rm -f /var/lib/slow-was-done; systemctl start --no-block asks")
    took = gone_after(200)
    print(f"### forced after {took} s")
    assert 55 < took < 100, took

with subtest("a program that is slow and does stop: it is waited for"):
    home.start()
    home.wait_for_unit("multi-user.target")
    home.succeed("journalctl -b -1 | grep -F 'reboot.target/start timed out'")
    home.succeed("test ! -e /var/lib/slow-was-done; systemctl start slow")
    home.succeed(LIMITED)
    home.succeed("systemctl start --no-block asks")
    took = gone_after(200)
    print(f"### a slow stop took {took} s")
    assert 28 < took < 55, took
    home.start()
    home.wait_for_unit("multi-user.target")
    home.succeed("test -e /var/lib/slow-was-done")
    home.fail("journalctl -b -1 | grep -F 'reboot.target/start timed out'")
