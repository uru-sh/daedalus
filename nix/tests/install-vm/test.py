import json
import os
import re
import shlex
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor

# From agent/e2e-install.sh: a release of this tree, with the installer beside
# it, and which systems to try.
FEED = os.environ["INSTALL_FEED"]
SYSTEMS = os.environ["INSTALL_SYSTEMS"].split()
CASES = os.environ["INSTALL_CASES"].split()
HOME_AT = "192.168.1.1"
INSTALL = f"curl -fsSL http://{HOME_AT}:8000/install.sh"
PASSWORD = "a long enough passphrase"
MODEL = "Tiny-Test-Model-GGUF"
WHO = "uru-apps"
APP = "memos"
ROWS = f"/var/lib/uru-apps/apps/{APP}/rows"
cookie = None
machines = []
here = threading.local()


# ── the home ──────────────────────────────────────────────────────────────

def as_home(words, user=USER):
    return f"setpriv --reuid={user} --regid=users --clear-groups {words}"


def ask(path, body=None):
    """A request of the owner's browser to the home."""
    more = f"-H {shlex.quote('cookie: ' + cookie)} " if cookie else ""
    if body is not None:
        more += f"--data {shlex.quote(json.dumps(body))} "
    return home.succeed(as_home(
        f"curl -sS -i --max-time 60 --unix-socket /run/daedalus-web/web.sock -H 'host: {SITE}' "
        f"-H 'origin: https://{SITE}' -H 'sec-fetch-site: same-origin' -H 'content-type: application/json' "
        f"{more} http://{SITE}{path}"
    )).replace("\r", "")


asked = 0


def value(id, data=None):
    global asked
    asked += 1
    out = ask(f"/operations/{id}", {
        "id": id, "version": 1, "revision": REVISION,
        "requestId": f"00000000-0000-4000-8000-{asked:012}", "input": data})
    head, body = out.split("\n\n", 1)
    assert " 200" in head.split("\n", 1)[0], out
    return json.loads(body)["value"]


def owner():
    """The first owner signs in; the key is what Ana pastes."""
    global cookie
    home.wait_for_unit("daedalus-controller")
    home.wait_until_succeeds(as_home(
        f"curl -sS --unix-socket /run/daedalus-web/web.sock -H 'host: {SITE}' http://{SITE}/access/api/session"), timeout=60)
    code = home.succeed(f"su - {USER} -c daedalus-access-setup").strip().split("\n")[-1].strip()
    out = ask("/access/api/setup", {"code": code, "username": "alice", "password": PASSWORD})
    assert " 200" in out.split("\n", 1)[0], out
    cookie = next(l for l in out.split("\n") if l.lower().startswith("set-cookie:")).split(":", 1)[1].split(";")[0].strip()
    return value("machine.list")["controller"]["fingerprint"]


def let_in():
    """The one that waits, approved: its id."""
    def waiting():
        return [m["pending"] for m in value("machine.list")["machines"] if m["pending"]]

    retry(lambda _: waiting() != [], timeout_seconds=90)
    new = waiting()[0]
    out = ask("/access/api/machine/approve", {"id": new["id"], "publicKey": new["public_key"], "password": PASSWORD})
    assert " 200" in out.split("\n", 1)[0], out
    connected(new["id"])
    return new["id"]


def connected(id):
    retry(lambda _: any(n["id"] == id and n["connected"] for n in value("machines.machine_nodes")), timeout_seconds=120)


# ── a new computer ────────────────────────────────────────────────────────

def computer(name, of, memory=3072, disk=None, card=3):
    at = f"{os.getcwd()}/{name}.qcow2"
    more = [disk] if disk else []
    subprocess.run([f"{QEMU}/qemu-img", "create", "-q", "-F", "qcow2", "-b", of, "-f", "qcow2", at, *more], check=True)
    m = create_machine(
        f"{QEMU}/qemu-system-x86_64 -enable-kvm -cpu host -m {memory} -smp 2 -no-reboot"
        f" -drive file={at},if=virtio,format=qcow2,cache=unsafe"
        f" -drive file={SEED},if=virtio,format=raw,readonly=on"
        " -netdev user,id=out -device virtio-net-pci,netdev=out,mac=52:54:00:aa:00:01"
        ' -netdev vde,id=house,sock="$QEMU_VDE_SOCKET_1" -device virtio-net-pci,netdev=house,mac=52:54:00:aa:00:0'
        f"{card}"
        " $QEMU_OPTS",
        name=name,
    )
    m.at = at
    here.last = m
    machines.append(m)
    return m


def up(m):
    m.start()
    m.wait_until_succeeds("systemctl is-system-running | grep -E 'running|degraded'", timeout=240)
    # The home still holds the calls of one whose power was cut, by their numbers.
    m.succeed("sysctl -qw net.ipv4.ip_local_port_range=\"$(shuf -i 20000-50000 -n 1) 60999\"")


def off():
    """The driver waits for ever for a computer it did not start by itself."""
    for m in machines:
        if m.booted:
            m.crash()


def install(m, more=""):
    # As Ana runs it: with sudo, and nobody to press Enter.
    return m.succeed(f"cd / && setsid -w sudo -u ana bash -o pipefail -c {shlex.quote(f'{INSTALL} | sudo sh -s -- {more}')} 2>&1", timeout=900)


# Everything the installer may write, with when it was written.
LOOK = (
    "{ find /etc /opt /usr/local /usr/bin /usr/lib/systemd /var/lib/daedalus-agent /var/lib/systemd/linger /home /root"
    " -not -path '*/logs*' -type f -printf '%p %m %U:%G %T@ %s\\n';"
    " find /etc /usr/local -type l -printf '%p -> %l\\n';"
    " dpkg-query -W; cat /etc/passwd /etc/group /etc/subuid; nft -s list ruleset 2>/dev/null; sysctl -a 2>/dev/null | grep -vE"
    " 'random|nr_free|dentry|file-nr|inode|ns_last_pid|nr_tty|pty.nr|sched_domain|/stat|keys|fs.quota|cad_pid|tcp_mem|netfilter.nf_conntrack_(count|max)|perf_event_max_sample';"
    " systemctl list-unit-files --no-legend | awk '{print $1, $2}'; } | sort"
)


def look(m, name):
    m.succeed(f"bash -c {shlex.quote(LOOK)} >/var/tmp/{name}")


def differ(m, was, now):
    return m.succeed(f"diff /var/tmp/{was} /var/tmp/{now} || true").strip()


def settled(m):
    """The computer as it stands once the home has told it everything."""
    def same(_):
        look(m, "once")
        time.sleep(8)
        look(m, "later")
        return differ(m, "once", "later") == ""

    retry(same, timeout_seconds=120)


def pid(m, unit="daedalus-agent.service"):
    return m.succeed(f"systemctl show -p MainPID --value {unit}").strip()


def well(m):
    """Installed whole."""
    m.wait_until_succeeds("timeout 5 daedalus-agent status >/dev/null 2>&1", timeout=60)
    m.succeed("test -z \"$(dpkg --audit)\"", "systemctl is-enabled daedalus-agent.service",
              "test -e /var/lib/systemd/linger/ana",
              "test \"$(dpkg-query -W -f='${db:Status-Status}' daedalus-agent-needs)\" = installed",
              "test ! -e /var/lib/daedalus-agent/adding-packages")
    half = m.succeed("find /opt/daedalus-agent /var/lib/daedalus-agent -name '*.new' -printf '%p %s %T+\\n'; date").strip()
    assert "\n" not in half, "half written: " + half


def podman(words):
    return (f"cd / && setpriv --reuid={WHO} --regid={WHO} --clear-groups env HOME=/var/lib/uru-apps/home "
            f"XDG_RUNTIME_DIR=/run/user/$(id -u {WHO}) podman {words}")


def sql(m, words):
    return m.succeed(podman(f"exec daedalus-{APP}.database psql -U memos -d memos -tAc {shlex.quote(words)}")).strip()


def swaps(m):
    return m.succeed("swapon --show=NAME --noheadings").split()


def out_of_memory(m, system):
    """What the agent asks podman (src/node/containers/ends.rs), of this
    system's podman and as the apps' user: a part that ran out of memory, and
    then ended for another reason."""
    kept = "--events-backend=file"
    image = m.succeed(podman("container inspect --format={{.ImageName}} daedalus-" + APP + ".database")).strip()
    script = shlex.quote("test -e /tmp/was && exit 7; touch /tmp/was; exec tail /dev/zero")
    since = m.succeed("date +%s").strip()
    m.succeed(podman(f"{kept} run --detach --name=light --network=none --memory=64m --memory-swap=64m "
                     f"--entrypoint=sh {image} -c {script}"))

    def asked(times):
        # `podman wait` of 4.9 is back before the end is written down.
        ends = (f"{kept} events --stream=false --since={since} --filter=container=light "
                "--filter=event=died --format={{.ContainerExitCode}}")
        m.wait_until_succeeds(f"test $({podman(ends)} | wc -w) = {times}", timeout=60)
        flag = m.succeed(podman("container inspect --format={{.State.OOMKilled}} light")).strip()
        return flag, m.succeed(podman(ends)).split()

    was = asked(1)
    print("ran out of memory:", was)
    # Ubuntu 24.04's podman (4.9) never says it, so no reason is given there.
    flag = "false" if system == "ubuntu-24.04" else "true"
    assert was == (flag, ["137"]), was
    m.succeed(podman(f"{kept} start light"))
    was = asked(2)
    print("then ended by itself:", was)
    assert was[1] == ["137", "7"], was
    m.succeed(podman("rm light"))


def opens(m):
    m.wait_until_succeeds("curl --silent --fail --max-time 10 http://memos.localhost/healthz", timeout=240)


def firewall(m, system):
    """What the distribution brings, on, with everything new from outside refused."""
    if system.startswith("ubuntu"):
        m.succeed("ufw --force enable")
        assert "deny (incoming)" in m.succeed("ufw status verbose")
    else:
        m.succeed("apt-get -qq update && apt-get -qq install -y nftables >/dev/null",
                  "cp /usr/share/doc/nftables/examples/workstation.nft /etc/nftables.conf",
                  "systemctl enable --now nftables && nft -s list ruleset | grep -q drop")


# ── what is tried on each system ──────────────────────────────────────────

def first(system, card):
    """The system as its maker gives it, started once: every case is a copy."""
    m = computer(f"{system}-first", IMAGES[system], disk="12G", card=card)
    m.start()
    m.wait_until_succeeds("cloud-init status --wait >/dev/null; test $? -ne 1", timeout=300)
    nobody_else(m)
    m.succeed("sync")
    m.shutdown()
    return m.at


def nobody_else(m):
    """The project's own servers are not to be found from a test."""
    for name in NOWHERE:
        assert m.succeed(f"getent ahosts {name} | cut -d' ' -f1 | sort -u").strip() == "127.0.0.1", name


def case_whole(system, image, key):
    m = computer(f"{system}-whole", image, memory=4096, card=2)
    up(m)
    firewall(m, system)
    if LIST:
        # As a start of the computer leaves it, and not as `firewall` did.
        m.succeed("sync")
        m.shutdown()
        up(m)
        m.succeed(f"cat >/var/tmp/list.sh <<'END'\n{LIST}\nEND", "bash /var/tmp/list.sh /var/tmp/looks/before")

    print(system, "one line installs it, and it asks to join")
    said = install(m, f"--key {key} --at {HOME_AT}:{PORT}")
    print(said)
    assert "Daedalus puts this on the computer" in said and "podman" in said
    well(m)
    # It had no swap: its memory is compressed, where its kernel can. Ubuntu 24.04's
    # for virtual machines cannot (linux-modules-extra has it).
    zram = ["/dev/zram0"] if system != "ubuntu-24.04" else []
    assert swaps(m) == zram, swaps(m)
    id = let_in()

    print(system, "again: nothing changes")
    settled(m)
    was = pid(m)
    said = install(m)
    look(m, "twice")
    assert differ(m, "once", "twice") == "" and pid(m) == was, differ(m, "once", "twice")
    assert "Daedalus puts this" not in said and "is here already" in said, said

    print(system, "an app of two parts, with its data")
    m.succeed("daedalus-agent allow on apps 2>&1", "daedalus-agent allow on models 2>&1")
    # The same switch, and it waits until the apps can run.
    print(m.succeed("daedalus-agent containers on 2>&1", timeout=120))
    m.succeed(f"cat >/var/tmp/plan.json <<'END'\n{PLAN}\nEND")
    print(m.succeed("daedalus-agent containers apply /var/tmp/plan.json 2>&1", timeout=900))
    opens(m)
    sql(m, "create table the_test as select 42 as n")
    may = m.succeed(podman("container inspect --format={{.HostConfig.MemorySwap}} daedalus-" + APP + "." + APP))
    assert int(may) == (768 if zram else 512) << 20, may
    out_of_memory(m, system)
    # Nobody runs a container as root.
    m.fail("pgrep -u root conmon")
    assert m.succeed(f"ps -o user:32= -C memos | sort -u").split() != ["root"]

    print(system, "a model, put there by the home")
    did = value("provider.install", {"machine": id, "version": "v2026.52.0"})
    assert did["ok"], did
    status = "/var/lib/daedalus-agent/providers/lemonade-install.json"
    m.wait_until_succeeds(f"grep -E '\"phase\": *\"(done|failed)\"' {status}", timeout=600)
    m.succeed(f"grep -E '\"phase\": *\"done\"' {status} || {{ cat {status}; false; }}")
    value("machine.policy", {"id": id, "set": {"providers": {"lemonade": {"port": 13305, "offer": True}}}})
    # A first install leaves it stopped: Start, as on the page.
    did = value("provider.power", {"machine": id, "wanted": "start"})
    assert did["ok"], did
    m.wait_until_succeeds("ss -Hltn | grep -F 0.0.0.0:13305", timeout=60)
    print(m.succeed("systemctl status lemond.service --no-pager | head -20; ls -la /etc/systemd/system/lemond.service"))
    assert m.succeed("ps -o user= -p $(systemctl show -p MainPID --value lemond.service)").strip() != "root"
    # The first load fetches the program that runs it, and the model.
    m.succeed(f"curl -sS --fail-with-body --max-time 800 -H 'content-type: application/json' --data "
              f"'{{\"model_name\": \"{MODEL}\"}}' http://127.0.0.1:13305/api/v1/pull || {{ journalctl --no-pager -u lemond | tail -30; false; }}", timeout=900)
    did = value("providers.load_provider_model", {"machine": id, "kind": "lemonade", "model": MODEL, "pinned": False, "replacing": None})
    assert did["ok"], did
    answers(system, id)
    # The firewall is still shut: the home came by the computer's own line.
    home.fail("curl -s --max-time 5 http://192.168.1.9:13305/api/v1/health")

    print(system, "the computer starts again")
    m.shutdown()
    up(m)
    connected(id)
    assert swaps(m) == zram, swaps(m)
    opens(m)
    assert sql(m, "select n from the_test") == "42"
    m.wait_until_succeeds("curl -sf http://127.0.0.1:13305/api/v1/health", timeout=120)
    answers(system, id)
    value("nodes.revoke_node", {"id": id})
    value("nodes.forget_node", {"id": id})

    if LIST:
        print(system, "taken off but for the data, which the next one finds")
        said = m.succeed("daedalus-agent uninstall keep-data --sure 2>&1")
        print(said)
        kept = ['/var/lib/private/lemonade', ROWS.rsplit("/", 2)[0]]
        assert all(k in said for k in kept), said
        m.succeed(f"find /var/lib/private/lemonade -name '*.gguf' | grep .", f"test -n \"$(ls {ROWS})\"")
        m.fail("command -v podman")
        m.fail("test -e /opt/daedalus-agent")
        install(m)
        well(m)
        m.succeed("daedalus-agent allow on apps 2>&1", "daedalus-agent containers on 2>&1", timeout=120)
        print(m.succeed("daedalus-agent containers apply /var/tmp/plan.json 2>&1", timeout=900))
        opens(m)
        assert sql(m, "select n from the_test") == "42"

        print(system, "taken off: the computer is as it was")
        print(m.succeed("daedalus-agent uninstall everything --sure 2>&1"))
        assert swaps(m) == [], swaps(m)
        m.succeed("bash /var/tmp/list.sh /var/tmp/looks/after",
                  # How much went by is no difference.
                  "sed -i -E 's/packets [0-9]+ bytes [0-9]+//' /var/tmp/looks/*/firewall")
        left = m.succeed("cd /var/tmp/looks; for w in $(ls before); do diff before/$w after/$w | sed -n \"s,^[<>],$w &,p\"; done || true")
        # Debian recommends it beside what was there, so apt calls it needed.
        stays = set(m.execute("dpkg -L dbus-user-session 2>/dev/null")[1].split())
        wrong = [l for l in left.splitlines() if not EXPECTED.search(l) and not stays.intersection(l.split())]
        assert not wrong, "\n".join(wrong)
    m.shutdown()


# What the system itself writes meanwhile (nix/tests/remove-vm/test.py), and
# an empty folder dpkg takes along with the last package that shares it.
# snapd, packagekitd and the like end by themselves where nothing asks them.
EXPECTED = re.compile(
    r" /var/lib/private$| /var/(log|cache|tmp|backups)(/|$)| /var/lib/(systemd|dbus|dpkg|apt|cloud|ubuntu-|update-|command-not-found|ucf|polkit|PackageKit|snapd|chrony)"
    r"| /etc/(resolv\.conf|machine-id|\.pwd\.lock|ld\.so\.cache|mtab|apparmor\.d/disable$)| /etc/(passwd|group|shadow|gshadow|subuid|subgid)-$"
    r"| /run/(needrestart|ufw\.lock)|systemd-fsckd|/packagekitd$|/snapd/snapd$|systemd --switched-root ")


def answers(system, id):
    """An app of the home asks a name, and this computer answers."""
    # The page's Apply writes this file: the computer, and the name it answers for.
    doc = {
        "schemaVersion": 2,
        "nodes": [{"id": id, "name": "studio", "os": "linux", "providers": {"lemonade": {"port": 13305}}}],
        "bindings": {system: {"machine": id, "kind": "lemonade", "model": MODEL, "revision": 1}},
    }
    home.succeed(f"cat >/var/lib/test-site/nodes.json <<'END'\n{json.dumps(doc)}\nEND")
    body = json.dumps({"model": system, "max_tokens": 16, "messages": [{"role": "user", "content": "Say hello."}]})

    def once(_):
        said = home.execute(
            f"word=$(cat {MODELS_KEY}); setpriv --reuid=990 --regid=nogroup --clear-groups curl -sS --max-time 120 --unix-socket /run/test-models/models.sock"
            f" -H \"authorization: Bearer $word\" -H 'content-type: application/json' --data {shlex.quote(body)}"
            f" http://models.test/{system}/v1/chat/completions")[1]
        print(system, "said", said[:600])
        try:
            return bool(json.loads(said)["choices"][0]["message"])
        except (ValueError, KeyError, IndexError):
            return False

    retry(once, timeout_seconds=90)


MOMENTS = {
    "packages come": "find /var/tmp/daedalus.*/archives -name '*.deb' | grep .",
    "packages are unpacked": "dpkg-query -W -f='${db:Status-Status}\\n' podman | grep -E 'unpacked|half'",
    "the program comes": "ls /opt/daedalus-agent/bin",
    "the program is there": "ls /opt/daedalus-agent/bin/daedalus-agent",
    "its service is written": "ls /etc/systemd/system/daedalus-agent.service",
    "its settings are written": "ls /var/lib/daedalus-agent/config.toml",
}


def case_cut(system, image, name, moment):
    m = computer(f"{system}-cut-{list(MOMENTS).index(name)}", image, memory=2048)
    up(m)
    m.succeed(f"cat >/run/cut.sh <<'END'\nwhile ! {{ {moment}; }} >/dev/null 2>&1; do sleep 0.02; done\n"
              "echo b >/proc/sysrq-trigger\nEND",
              "systemd-run --unit=cut --collect bash /run/cut.sh",
              f"systemd-run --unit=first --collect -E SUDO_USER=ana sh -c {shlex.quote(INSTALL + ' | sh')}")
    try:
        retry(lambda _: m.process.poll() is not None, timeout_seconds=120)
    except Exception:
        print(system, "was not cut when", name, m.execute("journalctl --no-pager -u first -u cut | tail -40; ls -la /opt")[1])
        raise
    m.wait_for_shutdown()
    up(m)
    print(system, "cut when", name)
    print(install(m))
    well(m)
    # Podman works for the account of the apps.
    m.succeed("daedalus-agent containers on 2>&1", timeout=120)
    m.shutdown()


def case_small(system, image):
    """Too little of something is said before anything is there."""
    m = computer(f"{system}-small", image, memory=1300)
    up(m)
    m.succeed("fallocate -l $(( ($(df -Pk / | awk 'NR == 2 {print $4}') - 900000) * 1024 )) /var/tmp/full")
    look(m, "before")
    said = m.fail(f"{INSTALL} | sh 2>&1")
    look(m, "after")
    print(said)
    assert "1.5 GB of free disk" in said and "Nothing was changed" in said, said
    assert differ(m, "before", "after") == "", differ(m, "before", "after")
    m.succeed("rm /var/tmp/full")
    print(install(m))
    well(m)
    said = m.fail("daedalus-agent allow on apps 2>&1")
    print(said)
    assert "Apps need 2 GB of memory" in said, said
    m.shutdown()


def case_refused(system, image):
    """Every computer it is not for: a sentence, and nothing written."""
    m = computer(f"{system}-refused", image, memory=2048)
    up(m)
    look(m, "before")

    def refused(words, before="true"):
        said = m.fail(f"{INSTALL} >/run/i.sh; unshare -m sh -c {shlex.quote(before + ' && sh /run/i.sh')} 2>&1")
        print(said)
        assert words in said and "Nothing was changed on this computer" in said, said

    def other(lines):
        return f"printf '{lines}' >/run/other && mount --bind /run/other $(readlink -f /etc/os-release)"

    if system == "debian-12":
        refused("Daedalus needs Debian 13 or newer. This computer has Debian GNU/Linux 12 (bookworm).")
    else:
        refused("This computer has Fedora Linux 44", other('ID=fedora\\nVERSION_ID=44\\nPRETTY_NAME="Fedora Linux 44"\\n'))
        refused("Daedalus needs Ubuntu 24.04 or newer", other('ID=ubuntu\\nVERSION_ID=22.04\\nPRETTY_NAME="Ubuntu 22.04.5 LTS"\\n'))
        refused("does not run it", "mount -t tmpfs none /run/systemd")
        refused("cgroups v2", "mount -t tmpfs none /sys/fs/cgroup")
        refused("/opt must be a folder that only root can change", "mount -t tmpfs -o mode=0777 none /opt")
        refused("This is a container (docker)", "touch /run/.containerenv && mount -t tmpfs none /run/systemd && echo docker >/run/systemd/container")
        m.succeed("rm -f /run/.containerenv")
    look(m, "after")
    assert differ(m, "before", "after") == "", differ(m, "before", "after")
    m.shutdown()


with subtest("a home, with its owner"):
    start_all()
    # Nothing outside the house answers it.
    home.fail("curl -s --max-time 5 https://1.1.1.1")
    key = owner()
    MODELS_KEY = home.succeed(f"find {KEYS} /home /var/lib -name models-key 2>/dev/null | head -1").strip()
    assert MODELS_KEY
    home.copy_from_host(FEED, "/var/lib/feed")
    home.succeed("systemd-run --unit=feed --collect -p WorkingDirectory=/var/lib/feed python3 -m http.server 8000")
    home.wait_until_succeeds("curl -sf http://127.0.0.1:8000/install.sh >/dev/null")

found = []

# Two at a time, each a computer of its own.
try:
    with ThreadPoolExecutor(2) as two:
        # One it is not for, beside those it is for.
        every = list(dict.fromkeys(SYSTEMS + (["debian-12"] if "refused" in CASES else [])))
        SYSTEMS = [s for s in every if s != "debian-12"]
        images = dict(zip(every, two.map(first, every, [2, 3] * 2)))

        def whole():
            for s in SYSTEMS:
                run(f"{s}: whole", case_whole, s, images[s], key)

        def run(name, case, *args):
            try:
                case(*args)
                print("DONE", name)
            except Exception as e:
                found.append(f"{name}: {e!r}"[:9000])
                print("FAILED", found[-1])
                # The next one has its address.
                if here.last.booted:
                    try:
                        print(here.last.execute("cat /var/lib/daedalus-agent/providers/lemonade-install.json;"
                                                " journalctl --no-pager -u daedalus-agent -u lemond | grep -v Progress | tail -60; ss -Hltnp;"
                                                " journalctl --no-pager -u lemond | grep -v Progress | grep -m1 -A25 'Installing llama';"
                                                " cd /var/lib/private/lemonade/bin/llamacpp/*/ && ls -la | head -40; ./llama-server --version; grep lemonade /proc/$(pgrep -o lemond)/mountinfo", timeout=30)[1])
                    except Exception as gone:
                        print("it says nothing more:", gone)
                    here.last.crash()

        def others():
            for s in SYSTEMS:
                if "refused" in CASES:
                    run(f"{s}: refused", case_refused, s, images[s])
                if "small" in CASES:
                    run(f"{s}: small", case_small, s, images[s])
                if "cut" in CASES:
                    for name, moment in MOMENTS.items():
                        run(f"{s}: cut when {name}", case_cut, s, images[s], name, moment)
            if "debian-12" in images:
                run("debian-12: refused", case_refused, "debian-12", images["debian-12"])

        jobs = [two.submit(others)] + ([two.submit(whole)] if "whole" in CASES else [])
        for j in jobs:
            j.result()
finally:
    off()

if not LIST:
    print("NOT TRIED: taking it off again (nix/tests/remove-vm is not in this tree)")
assert not found, "\n\n".join(found)
