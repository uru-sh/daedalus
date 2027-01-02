import base64
import json
import os
import shlex
import subprocess
import time
from types import SimpleNamespace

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
        f"systemd-run --unit=test-outside --collect ip netns exec out {PRETEND} outside"
        f" --account {ACCOUNT} --program {REAL} --certificate {CERTIFICATE}",
        f"systemd-run --unit=test-listen --collect {PRETEND} listen",
        f"systemd-run --unit=test-registry --collect {REGISTRY}",
    )


def visit(name, key=""):
    """What somebody out there gets at that address: the number, and the page."""
    number, _, page = m.succeed(f"{PRETEND} visit {name}.example.org {key}").partition("\n")
    return number, page


def gets(name, key, want, timeout=120):
    """The app's own page, or another."""
    m.wait_until_succeeds(f"test \"$({PRETEND} visit {name}.example.org {key} | tail -n +2)\" {want} page", timeout=timeout)


# ── the owner at their page ───────────────────────────────────────────────

SITE = "daedalus.localhost"
PASSWORD = "a long enough passphrase"
WRONG = "another long passphrase"
cookie = revision = None
asked = 0


def as_ana(words):
    return m.succeed(f"su - ana -c {shlex.quote(words)}")


def ask(path, body=None):
    """What her browser asks of the home's page: the number, the cookie, the answer."""
    more = f"-H {shlex.quote('cookie: ' + cookie)} " if cookie else ""
    if body is not None:
        more += f"--data {shlex.quote(json.dumps(body))} "
    out = as_ana(
        f"{CURL} -sS -i --max-time 120 --resolve {SITE}:80:127.0.0.1 -H 'origin: http://{SITE}'"
        f" -H 'sec-fetch-site: same-origin' -H 'content-type: application/json' {more}http://{SITE}{path}"
    ).replace("\r", "")
    head, _, text = out.partition("\n\n")
    came = [line.split(":", 1)[1].split(";")[0].strip() for line in head.split("\n") if line.lower().startswith("set-cookie:")]
    return int(head.split()[1]), came, json.loads(text)


def home_is_up():
    m.wait_until_succeeds(
        f"su - ana -c \"{CURL} -sf --resolve {SITE}:80:127.0.0.1 http://{SITE}/access/api/session\"", timeout=180)


def value(id, data=None):
    global asked, revision
    if revision is None:
        revision = ask("/operations/bootstrap")[2]["revision"]
    asked += 1
    number, _, said = ask(f"/operations/{id}", {
        "id": id, "version": 1, "revision": revision,
        "requestId": f"00000000-0000-4000-8000-{asked:012}", "input": data})
    assert number == 200, (id, number, said)
    return said["value"]


def page():
    """What it shows, each part by its name."""
    return json.loads(json.dumps(value("address.page")), object_hook=lambda o: SimpleNamespace(**o))


def until(what, is_so, timeout=120):
    """The page, once it shows that."""
    seen = None
    for _ in range(timeout):
        seen = page()
        if is_so(seen):
            return seen
        time.sleep(1)
    raise AssertionError(f"not {what}: {seen}")


def of(app, seen=None):
    return next(a for a in (seen or page()).apps if a.app == app)


def sign_in():
    """She presses it, and says yes at Cloudflare in her browser."""
    said = value("address.sign_in")
    assert said["ok"], said
    link = until("a page to open", lambda p: p.signIn.page).signIn.page
    came = as_ana(f"{CURL} -sSL --cacert {CERTIFICATE}/ca.pem {shlex.quote(link)}")
    assert came.startswith("Connected."), came
    seen = until("signed in", lambda p: getattr(p.signIn, "is") == "in")
    assert [(d.name, d.account) for d in seen.signIn.domains] == [("example.org", "Somebody")], seen


def press(app, label, password=PASSWORD):
    return ask("/access/api/address/show", {"app": app, "label": label, "domain": "example.org", "password": password})


def over(timeout=420):
    """How the change ended, read and put away as the page does."""
    job = until("over", lambda p: p.job and p.job.over, timeout).job
    value("address.read")
    return job


def show(app, label):
    sign_in()
    number, _, said = press(app, label)
    assert number == 200, said
    pretend_runs()
    job = over()
    assert not job.error and not job.copy, job
    seen = of(app).address
    assert seen.open and seen.address == f"https://{label}.example.org", seen
    return value("address.key", {"app": app})["key"]


def pretend_runs():
    """What the agent brought is its maker's own program, which cannot speak to a
    pretend Cloudflare. The pretend one takes its place, and is the one that runs."""
    m.wait_until_succeeds(f"test -e {PLACE}/way-in && test -e {OURS}/program.json", timeout=180)
    if m.execute(f"cmp -s {PRETEND} {PLACE}/way-in")[0] == 0:
        return
    m.succeed(f"cmp {REAL} {PLACE}/way-in")
    m.succeed(f"cp {PRETEND} {PLACE}/other && chmod 755 {PLACE}/other && cp {PRETEND_NOTE} {OURS}/other"
              f" && mv {OURS}/other {OURS}/program.json && mv {PLACE}/other {PLACE}/way-in"
              f" && {{ systemctl kill -s KILL {UNIT} || true; }}")


# ── what is at Cloudflare ─────────────────────────────────────────────────

ACCOUNT = "/var/lib/test/cloudflare.json"
ZONE = "b" * 32
# Somebody else's, in the same account: it is there at the end as at the start.
FOREIGN = {
    "Records": [
        {"zone": ZONE, "id": "1" * 32, "type": "A", "name": "shelf.example.org", "content": "198.51.100.9", "proxied": True, "ttl": 1},
        {"zone": ZONE, "id": "2" * 32, "type": "CNAME", "name": "old.example.org",
         "content": "00000000-0000-4000-8000-000000000001.cfargotunnel.com", "proxied": True, "ttl": 1, "comment": "my own"},
        {"zone": ZONE, "id": "3" * 32, "type": "TXT", "name": "example.org", "content": "\"v=spf1 -all\"", "proxied": False, "ttl": 1},
    ],
    "Tunnels": [{"id": "00000000-0000-4000-8000-000000000001", "name": "by-hand", "deleted_at": None,
                 "account_tag": "a" * 32, "tun_type": "cfd_tunnel", "config_src": "local", "secret": "x"}],
}


def account(**change):
    """What it holds. With a change: so it is from now on."""
    if change:
        now = {**json.loads(m.succeed(f"cat {ACCOUNT}")), **change}
        m.succeed(f"printf %s {shlex.quote(json.dumps(now))} > {ACCOUNT} && sync {ACCOUNT}")
    return json.loads(m.succeed(f"cat {ACCOUNT}"))


def stands():
    """The names and the tunnels that are not somebody else's; those are as they were."""
    now = account()
    for what, those in FOREIGN.items():
        for one in those:
            there = next(t for t in now[what] if t["id"] == one["id"])
            assert {**there, "status": None} == {**one, "status": None}, there
    theirs = {one["id"] for those in FOREIGN.values() for one in those}
    return (sorted(r["name"].split(".")[0] for r in now["Records"] if r["id"] not in theirs),
            [t["id"] for t in now["Tunnels"] if t["id"] not in theirs and not t["deleted_at"]])


def signed_out():
    """No key to the account is good any more."""
    until("signed out", lambda p: getattr(p.signIn, "is") == "out")
    assert not account()["Keys"], "a sign-in is still open"


def front():
    """What the front of this computer keeps of its addresses."""
    text = m.succeed(f"cat {DATA}/front.json 2>/dev/null || echo '{{}}'")
    return json.loads(text).get("public") or {}


def power_cut():
    m.crash()
    m.start()
    around()
    room_for_this_build()
    m.succeed("systemctl daemon-reload && systemctl restart daedalus-agent")
    m.wait_until_succeeds(f"{CURL} -sf http://127.0.0.1:5000/v2/", timeout=60)
    home_is_up()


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
        m.wait_until_succeeds("mkdir -p /var/lib/test", timeout=120)
        start = {**FOREIGN, "Zones": [{"id": ZONE, "name": "example.org", "status": "active",
                                       "account": {"id": "a" * 32, "name": "Somebody"}}]}
        m.succeed(f"printf %s {shlex.quote(json.dumps(start))} > {ACCOUNT}")
        around()
        m.succeed("echo nameserver 1.1.1.1 > /etc/resolv.conf",
                  f"mkdir -p /etc/ssl/certs && cp {CERTIFICATE}/ca.pem /etc/ssl/certs/ca-certificates.crt")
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

    with subtest("the last address gone, all of it is"):
        # In one breath: "gone" is said once it has ended, and not at the agent's next look.
        m.succeed("pgrep -x way-in && daedalus-agent way-in remove && ! pgrep -x way-in")
        nothing_left("the last address")

    with subtest("a disk that was copied opens nothing on another computer"):
        put(PRETEND, PRETEND_NOTE)
        state("connected")
        m.succeed(f"grep -q '\"computer\":' {OURS}/wanted.json"
                  f" && sed -i 's/\"computer\":\"[0-9a-f]*\"/\"computer\":\"another\"/' {OURS}/wanted.json")
        nothing_left("a copied disk")

    with subtest("the computer keeps a home, with an owner and two apps"):
        # From here on the door is the front's own, and the home says what runs.
        m.succeed("systemctl stop test-door-of-front", f"rm -f {DOOR}")
        m.succeed("mkdir -p /run/test/home; export HOME=/run/test/home TMPDIR=/run/test; " + PUSH)
        m.succeed("daedalus-agent containers on 2>&1")
        as_ana("daedalus-agent home start 2>&1")
        m.wait_until_succeeds("su - ana -c 'daedalus-agent home' | grep -q http", timeout=120)
        m.succeed(f"printf '\\n[controller.cloudflare]\\nclient = \"a-client\"\\nrights = \"some rights\"\\n' >> {DATA}/config.toml",
                  f"mkdir -p {DATA}/home/site && cp -rL --no-preserve=mode {FOLDERS} {DATA}/home/site/apps && systemctl restart daedalus-agent")
        home_is_up()
        code = as_ana("daedalus-agent home").strip().split("#")[1].split()[0]
        number, came, said = ask("/access/api/setup", {"code": code, "username": "ana", "password": PASSWORD})
        assert number == 200, said
        cookie = came[0]
        for app in ["board", "shelf"]:
            print(value("home.add_app", {"id": app}))
        seen = until("two apps that run", lambda p: len(p.apps) == 2 and all(a.runs and not a.cannot for a in p.apps), 300)
        assert seen.offered and not seen.left and not any(a.address for a in seen.apps), seen
        # No app opens an address by being there.
        m.fail(f"test -e {DOOR}")
        nothing_left("adding apps")

    with subtest("a name that somebody uses is not taken, and a wrong password begins nothing"):
        sign_in()
        before = account()
        number, _, said = press("board", "board", WRONG)
        assert number in [401, 403], (number, said)
        assert not page().job
        number, _, said = press("board", "shelf")
        assert number == 200, said
        job = over()
        assert job.taken and job.error, job
        assert account()["Writes"] == before["Writes"] and stands() == ([], [])
        assert not of("board").address and not front()
        # Nothing was begun, so she is still signed in, until she says otherwise.
        assert getattr(page().signIn, "is") == "in"
        value("address.sign_out")
        signed_out()

    with subtest("cut off at each step, it is closed, and goes on where it was"):
        for cut in ["POST cfd_tunnel", "POST dns_records", "GET token"]:
            sign_in()
            account(Cut=cut, Off=False)
            number, _, said = press("board", "board")
            assert number == 200, said
            job = over()
            print(cut, job)
            assert job.error and not job.taken, job
            seen = of("board").address
            assert seen and not seen.open and seen.again, seen
            assert not any(a["open"] for a in front().values()), cut
            account(Cut="", Off=False)
        # The power goes while its maker's program has no line: the last step.
        sign_in()
        press("board", "board")
        until("the last step", lambda p: p.job and p.job.step == "outside")
        assert stands()[0] == ["board"] and len(stands()[1]) == 1, stands()
        power_cut()
        pretend_runs()
        key = {"board": show("board", "board")}
        assert stands()[0] == ["board"] and len(stands()[1]) == 1, stands()
        signed_out()
        gets("board", key["board"], "=")

    with subtest("a second app, and each opens to its own key alone"):
        key["shelf"] = show("shelf", "books")
        assert key["shelf"] != key["board"]
        tunnel = stands()[1][0]
        assert stands() == (["board", "books"], [tunnel]), stands()
        gets("books", key["shelf"], "=")
        # A name that leads here by somebody's own hand, and no app has.
        nobodys = {"zone": ZONE, "id": "4" * 32, "type": "CNAME", "name": "nobody.example.org",
                   "content": f"{tunnel}.cfargotunnel.com", "proxied": True, "ttl": 1}
        account(Records=account()["Records"] + [nobodys])
        FOREIGN["Records"].append(nobodys)
        nobody = visit("nobody")
        print(nobody)
        for other in ["", key["shelf"]]:
            assert visit("board", other) == nobody, visit("board", other)
        assert nobody[0] == "403" and "board" not in nobody[1].lower(), nobody
        assert until("a last visit", lambda p: of("board", p).address.last, 30)

    with subtest("a new key: the one before opens nothing from then on"):
        number, _, said = ask("/access/api/address/key", {"app": "board", "password": WRONG})
        assert number in [401, 403], (number, said)
        assert visit("board", key["board"])[1].strip() == "page"
        number, _, said = ask("/access/api/address/key", {"app": "board", "password": PASSWORD})
        assert number == 200 and said["key"] != key["board"], number
        was, key["board"] = key["board"], said["key"]
        assert visit("board", was) == nobody
        gets("board", key["board"], "=")
        gets("books", key["shelf"], "=")

    with subtest("the power cut: it is open again, to the same key alone"):
        power_cut()
        gets("board", key["board"], "=", timeout=300)
        assert visit("board") == nobody == visit("board", key["shelf"]) == visit("board", was)

    with subtest("closed without the internet, and the other one goes on"):
        rules = [f"ip rule %s pref 10 to {ip} unreachable" for ip in ["1.1.1.1", "198.41.192.7", "104.18.0.109"]]
        m.succeed(*[rule % "add" for rule in rules])
        m.fail(f"{CURL} -s -k -m 3 https://1.1.1.1/")
        said = value("address.close", {"app": "board"})
        assert said["ok"], said
        seen = page()
        assert not of("board", seen).address and [left.name for left in seen.left] == ["board.example.org"], seen
        assert not front()["board"]["open"]
        m.succeed(*[rule % "del" for rule in rules])
        gets("books", key["shelf"], "=")
        assert visit("board", key["board"]) == nobody
        # Nobody signed in, so its name is still there.
        assert stands()[0] == ["board", "books"]
        power_cut()
        gets("books", key["shelf"], "=", timeout=300)
        assert visit("board", key["board"]) == nobody

    with subtest("opened again, and its name is not made twice"):
        key["board"] = show("board", "board")
        assert stands() == (["board", "books"], [tunnel]), stands()
        assert not page().left
        gets("board", key["board"], "=")

    with subtest("a home put back on another computer is closed, and asks before it changes anything"):
        m.succeed("systemctl stop daedalus-agent",
                  f"grep -q '\"at\":' {DATA}/addresses.json"
                  f" && sed -i 's/\"at\":\"[^\"]*\"/\"at\":\"another\"/' {DATA}/addresses.json",
                  "systemctl start daedalus-agent")
        home_is_up()
        until("closed", lambda p: not any(a.address and a.address.open for a in p.apps), 30)
        for app, name in [("board", "board"), ("shelf", "books")]:
            gets(name, key[app], "!=", timeout=60)
        assert not any(a["open"] for a in front().values())
        before = account()["Writes"]
        sign_in()
        press("board", "board")
        job = over()
        print(job)
        # The name that is asked for stays; the other one would go.
        assert job.copy == ["books.example.org"], job
        assert account()["Writes"] == before and stands() == (["board", "books"], [tunnel]), stands()
        value("address.copy", {"lives": False})
        key["board"] = show("board", "board")
        gets("board", key["board"], "=")
        assert visit("books", key["shelf"])[1].strip() != "page"

    with subtest("taken away at Cloudflare, with all that was here"):
        for app in ["board", "shelf"]:
            value("address.close", {"app": app})
        m.wait_until_fails("pgrep -x way-in", timeout=60)
        sign_in()
        computer = of("board").computer
        said = value("address.remove", {"computer": computer})
        assert said["ok"], said
        job = over()
        assert not job.error, job
        assert stands() == ([], []), stands()
        signed_out()
        until("nothing left", lambda p: not p.left)
        nothing_left("the last address of a home")
        m.wait_until_succeeds(f"! grep -q -e {key['board']} -e {key['shelf']} {DATA}/front.json", timeout=60)

    with subtest("no secret of it stands where it should not"):
        key["last"] = show("board", "board")
        now = account()
        secrets = [*now["Given"], *[t["secret"] for t in now["Tunnels"] if t["secret"] != "x"], was, *key.values()]
        # Each as it is, and as it lies in the program's key.
        secrets += [base64.b64encode(s.encode()).decode().rstrip("=")[:24] for s in secrets]
        assert all(len(s) >= 20 for s in secrets), "a secret too short to look for"
        m.succeed("{ " + "".join(f"printf '%s\\n' {shlex.quote(s)};" for s in secrets) + " } > /run/test/secrets")
        m.succeed("for p in /proc/[0-9]*; do tr '\\0' ' ' < $p/cmdline; echo; done > /run/test/commands 2>/dev/null || true",
                  "journalctl --no-pager > /run/test/journal")
        # A search that can find: the front has to have the last one.
        m.succeed(f"grep -q -F -f /run/test/secrets {DATA}/front.json")
        m.fail("grep -q -F -f /run/test/secrets /run/test/commands /run/test/journal")
        found = m.execute(f"grep -r -l -a -F -f /run/test/secrets {DATA} {PLACE}")[1].split()
        assert set(found) <= {f"{DATA}/front.json", f"{OURS}/key"}, found

    with subtest("and so with uninstall, while it runs"):
        m.succeed("pgrep -x way-in")
        said = m.succeed("daedalus-agent uninstall keep-data --sure 2>&1")
        print(said)
        assert "stay at Cloudflare" in said, said
        m.fail(f"test -e {OURS}.lock")
        nothing_left("uninstall")
finally:
    # The driver waits for ever for a computer it did not start by itself.
    if m.booted:
        m.crash()
