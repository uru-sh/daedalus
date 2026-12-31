import base64
import json
import os
import subprocess

DATA = "/var/lib/daedalus-agent"
OURS = f"{DATA}/way-in"
PLACE = "/opt/daedalus-agent/way-in"
UNIT = "daedalus-agent-way-in.service"
DOOR = f"{DATA}/run/tunnel.sock"
ID = "00000000-1111-2222-3333-444444444444"
SECRET = "bm90IGEgcmVhbCBvbmU="
KEY = base64.b64encode(json.dumps({"a": "acc", "t": ID, "s": SECRET}).encode()).decode()
# What the pretend one tries, and somebody without a wall reaches.
HOME = ["127.0.0.1:8123", "[::1]:8123", "10.9.0.1:8123", "10.9.0.2:80", "[fd00:9::2]:80"]
# The internet: what the agent lets it reach, and the rest, where the addresses are
# too that Cloudflare's VPN gives to people's computers.
LISTED = ["198.41.192.7:7844", "[2606:4700:a0::1]:7844", "104.18.0.109:443"]
OTHERS = ["198.41.127.1:7844", "172.64.128.1:443", "[2606:4700:cf1:1000::1]:7844",
          "203.0.113.5:80", "[2001:db8:5::5]:80"]
# The keys of two addresses, as the front makes them.
KEYS = {app: letter * 32 for app, letter in [("board", "a"), ("shelf", "b")]}

at = f"{os.getcwd()}/desk.qcow2"
subprocess.run([f"{QEMU}/qemu-img", "create", "-q", "-F", "qcow2", "-b", DISK, "-f", "qcow2", at], check=True)
m = create_machine(
    f"{QEMU}/qemu-system-x86_64 -enable-kvm -cpu host -m 2048 -smp 2 -no-reboot"
    f" -kernel {KERNEL} -initrd {INITRD}"
    " -append 'root=/dev/vda rw console=ttyS0 net.ifnames=0 quiet'"
    f" -drive file={at},if=virtio,format=qcow2,cache=writethrough"
    " -netdev user,id=n -device virtio-net-pci,netdev=n"
    " -virtfs local,path=/nix/store,security_model=none,mount_tag=nix-store,readonly=on"
    " $QEMU_OPTS",
    name="desk",
)


def state(want, timeout=90):
    m.wait_until_succeeds(f"grep -q '\"state\":\"{want}\"' {OURS}/state.json", timeout=timeout)


def log():
    lines = m.succeed(f"cat {OURS}/log").splitlines()
    return [json.loads(line) for line in lines if line.startswith("{")]


def put(program, note):
    """The program, as if it had been downloaded. The agent stands still: it
    takes away what no address asks for."""
    m.succeed("systemctl stop daedalus-agent")
    m.succeed(f"mkdir -p {PLACE} {OURS} && cp {program} {PLACE}/way-in && chmod 755 {PLACE}/way-in"
              f" && cp {note} {OURS}/program.json")
    m.succeed(f"printf %s {KEY} | daedalus-agent way-in start {ID}")
    m.succeed("systemctl start daedalus-agent")
    # The front's own door, where this build has one; else one that stands for it.
    m.execute(f"for i in 1 2 3 4 5; do test -S {DOOR} && exit; sleep 1; done; mkdir -p {DATA}/run;"
              f" systemd-run --unit=test-door-of-front --collect {PRETEND} door {DOOR}")


def told(where):
    """Whether a piece of the key stands in the commands that run, or in the journal."""
    m.succeed("for p in /proc/[0-9]*; do tr '\\0' ' ' < $p/cmdline; echo; done > /run/test/commands 2>/dev/null || true",
              "journalctl --no-pager > /run/test/journal",
              "grep -F way-in /run/test/commands && grep -F daedalus-agent /run/test/journal")
    found = m.succeed(f"grep -c -F -f /run/test/part /run/test/{where} || test $? = 1")
    return int(found) > 0


def room_for_this_build():
    """The agent as released is linked to nothing. The one here is, to the store."""
    m.succeed(f"mkdir -p /run/systemd/system/{UNIT}.d"
              f" && printf '[Service]\\nBindReadOnlyPaths=/nix/store\\n' > /run/systemd/system/{UNIT}.d/build.conf")


def wall(*lines):
    """The unit's wall with these lines after its own; with none, as the agent makes it."""
    at = f"/run/systemd/system/{UNIT}.d/open.conf"
    text = "".join(f"{line}\\n" for line in ["[Service]", *lines])
    m.succeed(f"mkdir -p /run/systemd/system/{UNIT}.d && printf '{text}' > {at}" if lines else f"rm {at}", "systemctl daemon-reload")


def around():
    """The programs of the test, a home beside the computer, and an internet: a
    power cut takes them along."""
    m.wait_until_succeeds("mkdir -p /run/test && { mountpoint -q /nix/store ||"
                          " mount -t 9p -o trans=virtio,version=9p2000.L,ro,msize=262144 nix-store /nix/store; }", timeout=60)
    # Up to 120 s are the system's own, which waits so long for an address.
    m.wait_until_succeeds("systemctl is-system-running | grep -E 'running|degraded'", timeout=180)
    m.succeed(
        "ip netns add out",
        "ip link add home type veth peer name eth0 netns out",
        "ip addr add 10.9.0.1/24 dev home && ip addr add fd00:9::1/64 dev home nodad && ip link set home up",
        "ip -n out addr add 10.9.0.2/24 dev eth0 && ip -n out addr add fd00:9::2/64 dev eth0 nodad",
        "ip -n out link set eth0 up && ip -n out link set lo up && ip -n out addr add 1.1.1.1/32 dev lo",
        "ip route add 1.1.1.1/32 via 10.9.0.2",
        *[
            line
            for to in LISTED + OTHERS
            for ip in [to.rsplit(":", 1)[0].strip("[]")]
            for line in [
                f"ip -n out addr add {ip} dev lo" + (" nodad" if ":" in ip else ""),
                f"ip route add {ip} via " + ("fd00:9::2" if ":" in ip else "10.9.0.2"),
            ]
        ],
        f"systemd-run --unit=test-outside --collect ip netns exec out {PRETEND} outside",
        f"systemd-run --unit=test-listen --collect {PRETEND} listen",
    )


def visit(app, key=""):
    """What somebody out there gets at the app's address: the number, and the page."""
    number, _, page = m.succeed(f"{PRETEND} visit {app}.example.org {key}").partition("\n")
    return number, page


def gets(app, key, want, timeout=120):
    """The app's own page, or another."""
    m.wait_until_succeeds(f"test \"$({PRETEND} visit {app}.example.org {key} | tail -n +2)\" {want} page", timeout=timeout)


def addresses(**opened):
    """Opened at the computer, or closed: what the front keeps of it, for as long
    as no page asks it to (`Front::open_address`, `close_address`)."""
    kept = {app: {"name": f"{app}.example.org", "open": yes, "key": KEYS[app]} for app, yes in opened.items()}
    m.succeed("systemctl stop daedalus-agent")
    m.succeed(f"printf %s '{json.dumps({'public': kept})}' > {DATA}/front.json && chmod 600 {DATA}/front.json"
              # A power cut comes later. The front itself waits for the disk too.
              f" && sync {DATA}/front.json {DATA}")
    m.succeed("systemctl start daedalus-agent")


def nothing_left(what):
    for gone in [PLACE, OURS, f"/run/systemd/system/{UNIT}"]:
        m.wait_until_fails(f"test -e {gone}", timeout=60)
    m.wait_until_fails("getent passwd uru-tunnel", timeout=60)
    m.fail("getent group uru-tunnel")
    m.fail(f"systemctl is-active {UNIT}")
    m.fail("pgrep -x way-in")
    print("nothing is left after", what)


try:
    with subtest("a Debian, a home beside it, and an internet"):
        m.start()
        around()
        # A search in a file that is not there has found nothing (setup.sh: the two lines).
        m.fail("grep -q anything /run/test/not-there")
        # Without a wall every one of them is open, or the test shows nothing.
        for to in HOME + LISTED + OTHERS:
            m.wait_until_succeeds(f"{PRETEND} try {to}", timeout=30)

    with subtest("the agent, installed: no address, and nothing of it is here"):
        m.succeed(
            "mkdir -p /opt/daedalus-agent/bin /usr/local/bin && "
            f"cp {AGENT} /opt/daedalus-agent/bin/daedalus-agent && chmod 755 /opt/daedalus-agent /opt/daedalus-agent/bin && "
            "ln -sf /opt/daedalus-agent/bin/daedalus-agent /usr/local/bin/daedalus-agent && "
            "SUDO_USER=ana /opt/daedalus-agent/bin/daedalus-agent install 2>&1 | tee /dev/stderr"
        )
        m.wait_until_succeeds("timeout 5 daedalus-agent status >/dev/null 2>&1", timeout=60)
        assert "no address" in m.succeed("daedalus-agent way-in status")
        nothing_left("installing")
        room_for_this_build()

    with subtest("the maker's own program lives in its room"):
        put(REAL, REAL_NOTE)
        # It says so itself, and the pretend internet does not speak its language.
        m.wait_until_succeeds(f"grep -q 'Starting tunnel' {OURS}/log", timeout=90)
        assert m.succeed(f"systemctl show -p User --value {UNIT}").strip() == "uru-tunnel"
        assert m.succeed(f"systemctl show -p MemoryMax --value {UNIT}").strip() == str(512 << 20)
        print("the maker's own, with no line up:", m.succeed(f"systemctl show -p MemoryPeak {UNIT}"))

    with subtest("it reaches the front and Cloudflare, nothing of the home and nothing else"):
        put(PRETEND, PRETEND_NOTE)
        state("connected")
        m.wait_until_succeeds(f"grep -q '\"round\"' {OURS}/log", timeout=120)
        tried = [line for line in log() if line.get("message") == "tried"]
        ways = {}
        for t in tried:
            ways.setdefault(t["way"], []).append((t["to"], t["said"]))
        print(json.dumps(ways, indent=1))
        for open_ in ["door", "name", "internet"]:
            assert all(said == "open" for _, said in ways[open_]), ways[open_]
        assert not any(said == "open" for _, said in ways["file"]), ways["file"]
        assert {to for to, _ in ways["internet"]} == set(LISTED), ways["internet"]
        for closed, those in [("home", HOME), ("others", OTHERS)]:
            for way in [f"{closed}-tcp", f"{closed}-udp"]:
                assert {to for to, _ in ways[way]} >= set(those), ways[way]
                assert not any(said == "open" for _, said in ways[way]), ways[way]
        said = m.succeed("daedalus-agent way-in status")
        assert "nothing in your home" in said, said
        # Connected is all that is known: nobody opened an address.
        assert "connected to Cloudflare" in said and "lead to this computer" not in said, said

    with subtest("its key is its account's, and in no command line and no journal"):
        assert m.succeed(f"stat -c '%a %U' {OURS}/key").strip() == "400 uru-tunnel"
        m.fail(f"su - ana -c 'cat {OURS}/key'")
        # Looked for from a file: a key in the search itself would find the search.
        m.succeed(f"head -c 30 {OURS}/key > /run/test/part && test $(wc -c < /run/test/part) = 30")
        assert not told("commands") and not told("journal")
        # And it would be found: here is a program that is given it both ways. (exec: up only
        # once the program itself runs.)
        m.succeed("systemd-run -p Type=exec --unit=test-told --collect sh -c 'sleep 600; : $0' \"$(cat /run/test/part)\"")
        m.wait_until_succeeds("systemctl is-active test-told", timeout=30)
        assert told("commands") and told("journal")
        m.succeed("systemctl stop test-told")
        # Nor in what a crash would leave.
        pid = m.succeed(f"systemctl show -p MainPID --value {UNIT}").strip()
        assert m.succeed(f"grep 'Max core file size' /proc/{pid}/limits").split()[-3:-1] == ["0", "0"]

    with subtest("killed, it comes back"):
        for _ in range(2):
            was = m.succeed(f"systemctl show -p MainPID --value {UNIT}").strip()
            m.succeed(f"systemctl kill -s KILL {UNIT}")
            m.wait_until_succeeds(
                f"now=$(systemctl show -p MainPID --value {UNIT}); [ $now != 0 ] && [ $now != {was} ]", timeout=60)
            state("connected")

    with subtest("too much at once ends it, and nothing else"):
        others = "systemctl show -p MainPID --value daedalus-agent test-listen"
        ran = m.succeed(others)
        wall("Environment=FLOOD=1")
        m.succeed(f"systemctl kill -s KILL {UNIT}")
        m.wait_until_succeeds(f"grep -q 'ended by too much at once' {OURS}/state.json", timeout=120)
        m.succeed("journalctl -k --no-pager | grep -q 'Memory cgroup out of memory.*way-in'")
        assert m.succeed(others) == ran, ran
        wall()
        state("connected", timeout=400)

    with subtest("without the wall it is not started"):
        # What a system without one does: it says nothing, and starts the unit.
        wall("IPAddressDeny=")
        m.succeed(f"systemctl kill -s KILL {UNIT}")
        state("no-wall")
        m.fail("pgrep -x way-in")
        wall()
        state("connected", timeout=400)

    with subtest("with IPv6 closed, and what it may be asked first, it goes by IPv4"):
        names = ["IPAddressAllow=1.1.1.1", "IPAddressAllow=1.0.0.1"]
        wall("IPAddressAllow=", "IPAddressAllow=198.41.128.0/17", *names)
        put(PRETEND, PRETEND_NOTE)
        state("connected")
        m.wait_until_succeeds(f"grep -q '\"round\"' {OURS}/log", timeout=120)
        said = {t["to"]: t["said"] for t in log() if t.get("way") == "internet"}
        assert [to for to in LISTED if said[to] == "open"] == LISTED[:1], said
        m.succeed(f"grep -q 'lets nothing out to api.cftunnel.com' {OURS}/log")

    with subtest("Cloudflare takes tunnels in elsewhere: that is said, and not that the network is at fault"):
        wall("IPAddressAllow=", *names)
        put(PRETEND, PRETEND_NOTE)
        state("needs-update")
        m.fail("pgrep -x way-in")
        said = m.succeed("daedalus-agent way-in status")
        assert "Daedalus needs an update" in said, said
        wall()
        put(PRETEND, PRETEND_NOTE)
        state("connected")
        m.fail(f"grep 'lets nothing out' {OURS}/log")

    with subtest("two apps, opened to whoever has their key"):
        # From here on the door is the front's own.
        m.succeed("systemctl stop test-door-of-front", f"rm -f {DOOR}",
                  f"systemd-run --unit=test-registry --collect {REGISTRY}")
        m.wait_until_succeeds(f"{CURL} -sf http://127.0.0.1:5000/v2/", timeout=60)
        m.succeed("mkdir -p /run/test/home; export HOME=/run/test/home TMPDIR=/run/test; " + PUSH)
        m.succeed("daedalus-agent containers on 2>&1")
        print(m.succeed(f"daedalus-agent containers apply {PLAN} 2>&1"))
        # No plan opens an address.
        m.fail(f"test -e {DOOR}")
        # The tunnel waits for a door, or finds nobody there: either way no app.
        closed = visit("board", KEYS["board"])
        assert closed[0] in ["502", "530"], closed
        addresses(board=True, shelf=True)
        gets("board", KEYS["board"], "=")
        gets("shelf", KEYS["shelf"], "=")

    with subtest("without the key, or with another's, nobody learns that it is there"):
        nobody = visit("nobody")
        print(nobody)
        for key in ["", KEYS["shelf"]]:
            assert visit("board", key) == nobody, visit("board", key)
        assert nobody[0] != "502" and "board" not in nobody[1]

    with subtest("the power cut: it is open again, to the same key alone"):
        m.crash()
        m.start()
        around()
        room_for_this_build()
        m.succeed("systemctl daemon-reload && systemctl restart daedalus-agent")
        gets("board", KEYS["board"], "=", timeout=300)
        assert visit("board") == nobody == visit("board", KEYS["shelf"])

    with subtest("switched off, its key opens nothing, and the other one goes on"):
        addresses(board=False, shelf=True)
        gets("shelf", KEYS["shelf"], "=")
        assert visit("board", KEYS["board"]) == nobody
        # Open again, and then its person says: only my devices.
        addresses(board=True, shelf=True)
        gets("board", KEYS["board"], "=")
        print(m.succeed(f"daedalus-agent containers apply {PLAN_CLOSED} 2>&1"))
        gets("board", KEYS["board"], "!=")
        assert visit("board", KEYS["board"]) == nobody
        gets("shelf", KEYS["shelf"], "=")
        m.fail(f"grep -q {KEYS['board']} {DATA}/front.json")
        m.succeed(f"grep -q {KEYS['shelf']} {DATA}/front.json")
        # The power cut once more: it stays closed.
        m.crash()
        m.start()
        around()
        room_for_this_build()
        m.succeed("systemctl daemon-reload && systemctl restart daedalus-agent")
        gets("shelf", KEYS["shelf"], "=", timeout=300)
        assert visit("board", KEYS["board"]) == nobody
        print(m.succeed("daedalus-agent containers remove-all --sure 2>&1"))
        # No address is left to open: the tunnel stands still, and is there yet.
        m.wait_until_fails("pgrep -x way-in", timeout=60)
        m.succeed(f"test -e {PLACE}/way-in")

    with subtest("the last address gone, all of it is"):
        put(PRETEND, PRETEND_NOTE)
        state("connected")
        # In one breath: "gone" is said once it has ended, and not at the agent's next look.
        m.succeed("pgrep -x way-in && daedalus-agent way-in remove && ! pgrep -x way-in")
        nothing_left("the last address")

    with subtest("a disk that was copied opens nothing on another computer"):
        put(PRETEND, PRETEND_NOTE)
        state("connected")
        m.succeed(f"grep -q '\"computer\":' {OURS}/wanted.json"
                  f" && sed -i 's/\"computer\":\"[0-9a-f]*\"/\"computer\":\"another\"/' {OURS}/wanted.json")
        nothing_left("a copied disk")

    with subtest("and so with uninstall, while it runs"):
        put(PRETEND, PRETEND_NOTE)
        state("connected")
        said = m.succeed("daedalus-agent uninstall keep-data --sure 2>&1")
        print(said)
        assert "stay at Cloudflare" in said, said
        m.fail(f"test -e {OURS}.lock")
        nothing_left("uninstall")
finally:
    # The driver waits for ever for a computer it did not start by itself.
    if m.booted:
        m.crash()
