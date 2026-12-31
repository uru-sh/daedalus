import itertools
import os
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from functools import partial

OLD, NEW = "daedalus-agent", "uru"
# What the app wrote.
ROWS = "/var/lib/uru-apps/*/board/rows/rows"
machines = []


def computer(name, of):
    at = f"{os.getcwd()}/{name}.qcow2"
    subprocess.run([f"{QEMU}/qemu-img", "create", "-q", "-F", "qcow2", "-b", of, "-f", "qcow2", at], check=True)
    m = create_machine(
        f"{QEMU}/qemu-system-x86_64 -enable-kvm -cpu host -m 2300 -smp 2 -no-reboot"
        f" -kernel {KERNEL} -initrd {INITRD}"
        " -append 'root=/dev/vda rw console=ttyS0 net.ifnames=0 quiet'"
        f" -drive file={at},if=virtio,format=qcow2,cache=writethrough"
        " -netdev user,id=n -device virtio-net-pci,netdev=n"
        " -virtfs local,path=/nix/store,security_model=none,mount_tag=nix-store,readonly=on"
        " $QEMU_OPTS",
        name=name,
    )
    # A step has a minute, unless it says more: one that hangs says where.
    m.succeed, m.fail = partial(m.succeed, timeout=60), partial(m.fail, timeout=60)
    m.at = at
    machines.append(m)
    return m


@contextmanager
def within(name, seconds):
    """The whole of it has an end too: whoever still waits then, for a start or an
    answer, loses the computer and says for what."""
    def end():
        print(f"HANGS {name}: more than {seconds} s, at the last step above of its computer")
        for m in machines:
            if m.name == name and m.process:
                m.process.kill()

    clock = threading.Timer(seconds, end)
    clock.start()
    try:
        yield
    finally:
        clock.cancel()


def up(m):
    """Started, with the programs of the test."""
    m.start()
    m.wait_until_succeeds("mkdir -p /run/test && { mountpoint -q /nix/store ||"
                          " mount -t 9p -o trans=virtio,version=9p2000.L,ro,msize=262144 nix-store /nix/store; }", timeout=90)


def off(m, limit):
    """It went off by itself, or the time is over."""
    end = time.monotonic() + limit
    while m.process.poll() is None:
        if time.monotonic() > end:
            for look in [
                "cat /opt/uru/*.json", "ls -la /opt/* /var/lib/uru /var/lib/daedalus-agent",
                "systemctl status --no-pager daedalus-agent uru", "journalctl -b -n 80 --no-pager",
                "tail -n 40 /var/lib/daedalus-agent/logs/* /var/lib/uru/logs/*",
            ]:
                print(m.execute(f"{look} 2>&1", timeout=60)[1])
            raise Exception(f"{m.name}: not at rest after {limit} s")
        time.sleep(0.2)
    m.wait_for_shutdown()


# What a computer is, before and after.
FACTS = (
    "cd {data}; sha256sum <identity.key; stat -c '%a %u' identity.key; sha256sum <config.toml;"
    f" cat session.json; cat {ROWS} | sha256sum"
)

def prepared():
    with subtest("an installed computer, with an app that runs"):
        first = computer("first", DISK)
        up(first)
        first.succeed(f"systemd-run --unit=test-registry --collect {REGISTRY}")
        first.wait_until_succeeds(f"{CURL} -sf http://127.0.0.1:5000/v2/", timeout=60)
        first.succeed("mkdir -p /run/test/home; export HOME=/run/test/home TMPDIR=/run/test; " + PUSH, timeout=120)
        first.wait_until_succeeds("systemctl is-system-running | grep -E 'running|degraded'", timeout=120)
        first.succeed(
            "mkdir -p /opt/daedalus-agent/bin /usr/local/bin && "
            f"cp {AGENT} /opt/daedalus-agent/bin/daedalus-agent && chmod 755 /opt/daedalus-agent /opt/daedalus-agent/bin && "
            "ln -sf /opt/daedalus-agent/bin/daedalus-agent /usr/local/bin/daedalus-agent && "
            "SUDO_USER=ana /opt/daedalus-agent/bin/daedalus-agent install 2>&1 | tee /dev/stderr",
            timeout=120,
        )
        first.wait_until_succeeds("timeout 5 daedalus-agent status >/dev/null 2>&1", timeout=60)
        first.succeed("daedalus-agent containers on 2>&1")
        print(first.succeed(f"daedalus-agent containers apply {PLAN} 2>&1", timeout=120))
        first.wait_until_succeeds(f"test -s {ROWS}", timeout=120)
        first.wait_until_succeeds("daedalus-agent containers status | grep -E '\"running\": *true'", timeout=120)
        conmons = first.succeed("pgrep -xc conmon").strip()
        facts = first.succeed(FACTS.format(data=f"/var/lib/{OLD}"))
        print("before:", conmons, facts)
        first.succeed("mkdir -p /var/test; sync")
        first.shutdown()
    return first.at, conmons, facts


def judged(m):
    m.succeed(f"systemd-run --unit=test-judge --collect bash {JUDGE} {conmons}")


def life(name, broken, cut):
    """One computer from the start of its move until it rests, the power gone at
    the `cut`-th place on the way. Whether there is such a place."""
    m = computer(name, installed)
    up(m)
    m.wait_until_succeeds("daedalus-agent containers status | grep -E '\"running\": *true'", timeout=180)
    if broken:
        m.succeed("touch /var/test/broken")
    if cut:
        m.succeed(f"echo {cut} > /run/test-cut; sync; systemd-run --unit=test-power --collect sh -c "
                  "'while [ ! -e /run/test-cut-now ]; do sleep 0.01; done;"
                  " { echo; echo THE POWER GOES: $(cat /run/test-cut-now); } > /dev/ttyS0; echo b > /proc/sysrq-trigger'")
    m.succeed("touch /var/test/go; sync")
    judged(m)
    # Less than the two minutes the old one watches: what works is not taken back.
    limit = 300 if broken else 150
    off(m, limit)
    up(m)
    was_cut = m.execute("test -e /var/test/rests")[0] != 0
    assert cut or not was_cut, "it went off by itself"
    if was_cut:
        judged(m)
        off(m, limit)
        up(m)
    # Started once more, as a computer is.
    of, other = (OLD, NEW) if broken else (NEW, OLD)
    run = f"/opt/{of}/bin/{of}"
    m.wait_until_succeeds(f"{run} containers status | grep -E '\"running\": *true'", timeout=180)
    assert m.execute("test -e /var/test/bad")[0] != 0, m.succeed("cat /var/test/bad")
    now = m.succeed(FACTS.format(data=f"/var/lib/{of}"))
    assert now == facts, f"not the same computer:\n{facts}\n{now}"
    # The place of before leads there, for who knows only that one.
    assert m.succeed(FACTS.format(data=f"/var/lib/{OLD}")) == facts
    m.succeed(f"systemctl is-active {of}.service", f"test $(pgrep -xc conmon) = {conmons}")
    m.wait_until_succeeds(f"XDG_RUNTIME_DIR=/run/user/1000 runuser -u ana -- systemctl --user is-active {of}-session.service", timeout=60)
    m.fail(f"test -e /etc/systemd/system/{other}.service")
    m.fail(f"test -e /etc/systemd/user/{other}-session.service")
    m.fail(f"test -e /opt/{other}/bin")
    m.succeed(f"test $(readlink -f /usr/local/bin/{of}) = {run}")
    m.fail(f"test -L /usr/local/bin/{other}")
    if not broken:
        m.fail(f"test -e /opt/{OLD}", "test -e /opt/uru/move.json", "test -e /opt/uru/answer.json")
        m.succeed(f"test -L /var/lib/{OLD}")
    m.crash()
    os.remove(m.at)
    return was_cut


found, cuts = [], {}
try:
    with within("first", 480):
        installed, conmons, facts = prepared()
    with subtest("the move, whole and with the power gone at every step"), ThreadPoolExecutor(3) as three:
        for broken in [False, True]:
            kind = "broken" if broken else "moves"
            if found:
                break
            with within(kind, 480):
                life(kind, broken, 0)
            print(f"DONE {kind}, whole")
            turn, over = itertools.count(1), threading.Event()

            def worker(broken=broken, kind=kind, turn=turn, over=over):
                while not over.is_set():
                    n = next(turn)
                    try:
                        with within(f"{kind}{n}", 480):
                            met = life(f"{kind}{n}", broken, n)
                        if not met:
                            over.set()
                            return
                        cuts[kind] = max(cuts.get(kind, 0), n)
                        print(f"DONE {kind}, cut {n}")
                    except Exception as e:
                        found.append(f"{kind}, cut {n}: {e!r}"[:3000])
                        print("FAILED", found[-1])
                        # Others wait for the lock this holds.
                        over.set()

            for w in [three.submit(worker) for _ in range(3)]:
                w.result()
finally:
    # The driver waits for ever for a computer it did not start by itself.
    for m in machines:
        if m.booted:
            m.crash()
print(f"CUTS {cuts}")
assert not found, "\n\n".join(found)
assert cuts.get("moves", 0) >= 15 and cuts.get("broken", 0) >= 15, f"too few places: {cuts}"
