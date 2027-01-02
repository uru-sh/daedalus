import base64
import itertools
import json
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
# What people bring to it, on a disk of theirs: where a home's pick puts it.
FILMS = "/mnt/films/uru-apps/board/films"
machines = []


def computer(name, of, films):
    at, beside = f"{os.getcwd()}/{name}.qcow2", f"{os.getcwd()}/{name}-films.qcow2"
    for disk, over in [(at, of), (beside, films)]:
        subprocess.run([f"{QEMU}/qemu-img", "create", "-q", "-F", "qcow2", "-b", over, "-f", "qcow2", disk], check=True)
    m = create_machine(
        f"{QEMU}/qemu-system-x86_64 -enable-kvm -cpu host -m 2300 -smp 2 -no-reboot"
        f" -kernel {KERNEL} -initrd {INITRD}"
        " -append 'root=/dev/vda rw console=ttyS0 net.ifnames=0 quiet'"
        f" -drive file={at},if=virtio,format=qcow2,cache=writethrough"
        f" -drive file={beside},if=virtio,format=qcow2,cache=writethrough"
        " -netdev user,id=n -device virtio-net-pci,netdev=n"
        " -virtfs local,path=/nix/store,security_model=none,mount_tag=nix-store,readonly=on"
        " $QEMU_OPTS",
        name=name,
    )
    # A step has a minute, unless it says more: one that hangs says where.
    m.succeed, m.fail = partial(m.succeed, timeout=60), partial(m.fail, timeout=60)
    m.at, m.beside = at, beside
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


def thrown(m):
    m.crash()
    os.remove(m.at)
    os.remove(m.beside)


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
    # A start does not wait for that disk.
    "systemctl start mnt-films.mount; cd {data}; sha256sum <identity.key; stat -c '%a %u' identity.key; sha256sum <config.toml;"
    f" cat session.json; cat {ROWS} /home/ana/Photos/one containers/places.json | sha256sum;"
    f" cat {FILMS}/one; stat -c '%a %u %g %i' {FILMS}; find /mnt/films -path '*lost+found' -prune -o -print | sort"
)

INSTALL = (
    "mkdir -p /opt/daedalus-agent/bin /usr/local/bin && "
    f"cp {AGENT} /opt/daedalus-agent/bin/daedalus-agent && chmod 755 /opt/daedalus-agent /opt/daedalus-agent/bin && "
    "ln -sf /opt/daedalus-agent/bin/daedalus-agent /usr/local/bin/daedalus-agent && "
    "SUDO_USER=ana /opt/daedalus-agent/bin/daedalus-agent install 2>&1 | tee /dev/stderr"
)


def images(m):
    m.succeed(f"systemd-run --unit=test-registry --collect {REGISTRY}")
    m.wait_until_succeeds(f"{CURL} -sf http://127.0.0.1:5000/v2/", timeout=60)
    m.succeed("mkdir -p /run/test/home; export HOME=/run/test/home TMPDIR=/run/test; " + PUSH, timeout=120)


def prepared():
    with subtest("an installed computer, with an app that runs"):
        blank = f"{os.getcwd()}/blank.qcow2"
        subprocess.run([f"{QEMU}/qemu-img", "create", "-q", "-f", "qcow2", blank, "6G"], check=True)
        first = computer("first", DISK, blank)
        up(first)
        images(first)
        first.wait_until_succeeds("systemctl is-system-running | grep -E 'running|degraded'", timeout=120)
        first.succeed(
            INSTALL,
            timeout=120,
        )
        first.wait_until_succeeds("timeout 5 daedalus-agent status >/dev/null 2>&1", timeout=60)
        first.succeed("daedalus-agent containers on 2>&1")
        # Their own folder, which an app sees: no move may touch it.
        first.succeed("mkdir /home/ana/Photos && echo a photo > /home/ana/Photos/one && chown -R ana:ana /home/ana/Photos"
                      " && chmod -R o+rwX /home/ana/Photos && daedalus-agent containers place board photos /home/ana/Photos 2>&1")
        # And one on another disk.
        first.succeed("mkfs.ext4 -q -L FILMS /dev/vdb && mkdir /mnt/films"
                      " && echo 'LABEL=FILMS /mnt/films ext4 nofail,x-systemd.device-timeout=5 0 0' >>/etc/fstab"
                      " && systemctl daemon-reload && mount /mnt/films"
                      f" && mkdir -p {FILMS} && echo a film > {FILMS}/one && chmod -R o+rwX /mnt/films/uru-apps"
                      f" && daedalus-agent containers place board films {FILMS} 2>&1")
        print(first.succeed(f"daedalus-agent containers apply {PLAN} 2>&1", timeout=120))
        first.wait_until_succeeds(f"test -s {ROWS}", timeout=120)
        first.wait_until_succeeds("daedalus-agent containers status | grep -E '\"running\": *true'", timeout=120)
        conmons = first.succeed("pgrep -xc conmon").strip()
        facts = first.succeed(FACTS.format(data=f"/var/lib/{OLD}"))
        print("before:", conmons, facts)
        first.succeed("mkdir -p /var/test; sync")
        first.shutdown()
    return (first.at, first.beside), conmons, facts


def judged(m):
    m.succeed(f"systemd-run --unit=test-judge --collect bash {JUDGE} {conmons}")


def life(name, broken, cut):
    """One computer from the start of its move until it rests, the power gone at
    the `cut`-th place on the way. Whether there is such a place."""
    m = computer(name, *installed)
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
    # Started once more, as a computer is. The app sees its films again.
    of, other = (OLD, NEW) if broken else (NEW, OLD)
    run = f"/opt/{of}/bin/{of}"
    m.wait_until_succeeds(f"{run} containers status | grep -E '\"running\": *true'", timeout=180)
    assert m.execute("test -e /var/test/bad")[0] != 0, m.succeed("cat /var/test/bad")
    now = m.succeed(FACTS.format(data=f"/var/lib/{of}"))
    assert now == facts, f"not the same computer:\n{facts}\n{now}"
    # The place of before leads there, for who knows only that one.
    assert m.succeed(FACTS.format(data=f"/var/lib/{OLD}")) == facts
    m.succeed(f"systemctl is-active {of}.service", f"test $(pgrep -xc conmon) = {conmons}")
    m.succeed("for p in $(grep -l ' /films ' /proc/[0-9]*/mountinfo 2>/dev/null); do"
              " grep -qx 'a film' ${p%mountinfo}root/films/one && exit; done; exit 1")
    m.wait_until_succeeds(f"XDG_RUNTIME_DIR=/run/user/1000 runuser -u ana -- systemctl --user is-active {of}-session.service", timeout=60)
    m.fail(f"test -e /etc/systemd/system/{other}.service")
    m.fail(f"test -e /etc/systemd/user/{other}-session.service")
    m.fail(f"test -e /opt/{other}/bin")
    m.succeed(f"test $(readlink -f /usr/local/bin/{of}) = {run}")
    if broken:
        m.fail("test -L /usr/local/bin/uru")
    else:
        # The old command goes on, and is the new program.
        m.succeed(f"{OLD} version | grep '^uru '", f"{OLD} status >/dev/null 2>&1")
        m.fail(f"test -e /opt/{OLD}", "test -e /opt/uru/move.json", "test -e /opt/uru/answer.json")
        m.succeed(f"test -L /var/lib/{OLD}")
    thrown(m)
    return was_cut


FULL = """
until grep -q '"'$1'"' /opt/uru/move.json 2>/dev/null; do sleep 0.03; done
fallocate -l $(($(df --output=avail -B1 / | tail -1) - 1048576)) /fill1
dd if=/dev/zero of=/fill2 bs=4k 2>/dev/null
dd if=/dev/zero of=/fill3 bs=512 2>/dev/null
tr -d '\\n ' </opt/uru/move.json >/run/full-at
"""


def full(name, step, broken):
    """The disk is full from `step` on for a while: one works, never both, and
    it goes on once there is room."""
    m = computer(name, *installed)
    up(m)
    m.wait_until_succeeds(f"{OLD} containers status | grep -E '\"running\": *true'", timeout=180)
    if broken:
        m.succeed("touch /var/test/broken")
    m.succeed(f"cat >/run/full.sh <<'END'{FULL}END", f"systemd-run --unit=test-full --collect bash /run/full.sh {step}")
    m.succeed("touch /var/test/go; sync")
    m.wait_until_succeeds("test -s /run/full-at", timeout=60)
    print(name, m.succeed("cat /run/full-at; df -B1 / | tail -1"))
    seen = []
    for _ in range(20):
        seen.append(" ".join(m.succeed(f"bash {JUDGE} who").split()))
        time.sleep(2)
    print(name, "who works, every two seconds:", seen)
    print(m.execute(f"journalctl -b -u {OLD} -u uru -n 12 --no-pager -o cat 2>&1")[1])
    assert "old new" not in seen, f"both work: {seen}"
    assert all(seen[8:]), f"nobody works on a full disk: {seen}"
    m.succeed(f"timeout 10 {OLD} status >/dev/null 2>&1", "rm -f /fill1 /fill2 /fill3")
    judged(m)
    off(m, 300 if broken else 150)
    up(m)
    m.succeed("test -e /var/test/rests")
    assert m.execute("test -e /var/test/bad")[0] != 0, m.succeed("cat /var/test/bad")
    assert m.succeed(FACTS.format(data=f"/var/lib/{OLD}")) == facts
    thrown(m)


def own_disk(name):
    """The data is a disk of its own, which keeps its name; and the person's session
    cannot be changed, which holds up nothing."""
    m = computer(name, *installed)
    up(m)
    data = f"/var/lib/{OLD}"
    wants = "/home/ana/.config/systemd/user/default.target.wants"
    # Without the service no app starts, and nothing in there is in use.
    m.succeed(f"systemctl disable {OLD}; sync")
    m.shutdown()
    up(m)
    m.succeed(
        "truncate -s 3G /own.img && mkfs.ext4 -q /own.img && mount -o loop /own.img /mnt",
        f"cp -a {data}/. /mnt/ && umount /mnt && rm -rf {data}/*",
        f"echo '/own.img {data} ext4 loop 0 0' >>/etc/fstab && systemctl daemon-reload && mount {data}",
        f"chattr +i {wants}",
        f"systemctl enable --now {OLD}",
    )
    m.wait_until_succeeds(f"{OLD} containers status | grep -E '\"running\": *true'", timeout=180)
    m.succeed("touch /var/test/go; sync")
    judged(m)
    off(m, 150)
    up(m)
    m.succeed("test -e /var/test/rests", f"mountpoint -q {data}")
    assert m.execute("test -e /var/test/bad")[0] != 0, m.succeed("cat /var/test/bad")
    # It was asked to change, and could not.
    m.fail(f"test -L {wants}/uru-session.service")
    m.succeed(f"test -L {wants}/{OLD}-session.service")
    m.fail("test -e /var/lib/uru", "test -e /etc/systemd/user/daedalus-agent-session.service")
    m.wait_until_succeeds("uru containers status | grep -E '\"running\": *true'", timeout=180)
    assert m.succeed(FACTS.format(data=data)) == facts
    thrown(m)


def kept(name):
    """Uru is taken off and the data stays; the old program is installed again, and
    moves again."""
    m = computer(name, *installed)
    up(m)
    m.succeed("touch /var/test/go; sync")
    gone = "test ! -e /opt/uru/move.json && test ! -e /etc/systemd/system/daedalus-agent.service && uru status >/dev/null 2>&1"
    m.wait_until_succeeds(gone, timeout=120)
    print(m.succeed("uru uninstall keep-data --sure 2>&1", timeout=120))
    m.fail("test -L /usr/local/bin/uru", "test -L /usr/local/bin/daedalus-agent", "test -e /opt/uru")
    m.succeed("test -d /var/lib/uru/containers", "rm /var/test/go")
    m.succeed(INSTALL, timeout=120)
    m.wait_until_succeeds(f"timeout 5 {OLD} status >/dev/null 2>&1", timeout=60)
    m.succeed("touch /var/test/go; sync")
    m.wait_until_succeeds(gone, timeout=120)
    thrown(m)


PLACE, UNIT, KEY = f"/opt/{OLD}/way-in", f"{OLD}-way-in.service", "b" * 32


def tunnel(name, broken):
    """An app with an address on the internet. Its tunnel goes along, one at most at
    any time, or is there again under the old name; and all of it goes with Uru."""
    m = computer(name, *installed)
    up(m)
    m.wait_until_succeeds("systemctl is-system-running | grep -E 'running|degraded'", timeout=180)
    internet(m)
    images(m)
    page = f"test \"$({PRETEND} visit shelf.example.org {KEY} | tail -n +2)\" = page"
    print(m.succeed(f"{OLD} containers apply {PLAN_OPEN} 2>&1", timeout=120))
    m.succeed(f"systemctl stop {OLD}")
    data, key = f"/var/lib/{OLD}", {"a": "acc", "t": "0000-1111", "s": "bm90IGEgcmVhbCBvbmU="}
    opened = {"public": {"shelf": {"name": "shelf.example.org", "open": True, "key": KEY}}}
    m.succeed(
        # The agent as released is linked to nothing. The one here is, to the store.
        f"mkdir -p /run/systemd/system/{UNIT}.d && printf '[Service]\\nBindReadOnlyPaths=/nix/store\\n' >/run/systemd/system/{UNIT}.d/build.conf",
        f"mkdir -p {PLACE} {data}/way-in && cp {PRETEND} {PLACE}/way-in && chmod 755 {PLACE}/way-in && cp {PRETEND_NOTE} {data}/way-in/program.json",
        f"printf %s {base64.b64encode(json.dumps(key).encode()).decode()} | {OLD} way-in start 0000-1111",
        f"printf %s '{json.dumps(opened)}' >{data}/front.json && chmod 600 {data}/front.json",
        f"systemctl start {OLD}",
    )
    m.wait_until_succeeds(page, timeout=180)
    was = m.succeed(f"sha256sum <{data}/way-in/key; cat {data}/way-in/wanted.json; getent passwd uru-tunnel")
    m.succeed("systemd-run --unit=test-two --collect sh -c"
              " 'while sleep 0.05; do [ $(pgrep -xc way-in) -le 1 ] || touch /run/two; done'")
    if broken:
        m.succeed("touch /var/test/broken")
    m.succeed("touch /var/test/go; sync")
    of, other = (OLD, NEW) if broken else (NEW, OLD)
    rests = ("grep -q '\"gone\"' /opt/uru/move.json && grep -qE '\"tries\": *2' /opt/uru/move.json" if broken
             else f"test ! -e /opt/uru/move.json && test ! -e /etc/systemd/system/{OLD}.service")
    m.wait_until_succeeds(f"{rests} && {of} status >/dev/null 2>&1", timeout=300)
    m.wait_until_succeeds(page, timeout=180)
    m.wait_until_succeeds(f"grep -qE '\"state\":\"(connected|answering)\"' /var/lib/{of}/way-in/state.json", timeout=90)
    print(m.succeed(f"{of} way-in status; systemctl cat {UNIT} | grep BindReadOnly"))
    assert was == m.succeed(f"sha256sum <{data}/way-in/key; cat {data}/way-in/wanted.json; getent passwd uru-tunnel")
    m.succeed(
        "test ! -e /run/two && test $(pgrep -xc way-in) = 1",
        f"systemctl cat {UNIT} | grep -F '\"/opt/{of}/bin/{of}\":/agent'",
        f"test \"$(stat -c '%a %U' /var/lib/{of}/way-in/key)\" = '400 uru-tunnel'",
        f"test ! -e /opt/{other}/bin",
    )
    assert m.succeed(FACTS.format(data=data)) == facts
    print(m.succeed(f"{of} uninstall everything --sure 2>&1", timeout=180))
    for gone in [f"/opt/{OLD}", "/opt/uru", data, "/var/lib/uru", "/var/lib/uru-apps", f"/run/systemd/system/{UNIT}"]:
        m.fail(f"test -e {gone} -o -L {gone}")
    m.fail("getent passwd uru-tunnel", "getent passwd uru-apps", "pgrep -x way-in")
    m.succeed("grep -q photo /home/ana/Photos/one", f"grep -qx 'a film' {FILMS}/one")
    thrown(m)


found, cuts = [], {}
try:
    with within("first", 480):
        installed, conmons, facts = prepared()
    with subtest("a full disk, an install over what was kept, and a way in from the internet"), ThreadPoolExecutor(3) as three:
        def one(name, what, *how):
            try:
                with within(name, 480):
                    what(name, *how)
                print(f"DONE {name}")
            except Exception as e:
                found.append(f"{name}: {e!r}"[:3000])
                print("FAILED", found[-1])

        for w in [
            three.submit(one, "fullhanding", full, "handing", False),
            three.submit(one, "fullhanded", full, "handed", True),
            three.submit(one, "kept", kept),
            three.submit(one, "owndisk", own_disk),
            three.submit(one, "tunnel", tunnel, False),
            three.submit(one, "tunnelback", tunnel, True),
        ]:
            w.result()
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
