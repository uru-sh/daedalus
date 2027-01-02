import json
import os
import subprocess
import time

GB = 1 << 30
SPARE = 64 << 20
WHO = "uru-apps"
AT = "/mnt/films/uru-apps/shelf/films"
APPS = "apps"
OWN = f"/var/lib/uru-apps/{APPS}/shelf"
machines = []


def image(name, size, how="qcow2"):
    at = f"{os.getcwd()}/{name}.img"
    subprocess.run([f"{QEMU}/qemu-img", "create", "-q", "-f", how, at, size], check=True)
    return at


def computer(name, more=""):
    at = f"{os.getcwd()}/{name}.qcow2"
    subprocess.run([f"{QEMU}/qemu-img", "create", "-q", "-F", "qcow2", "-b", DISK, "-f", "qcow2", at], check=True)
    # Its own disk first, by hand: one given as `if=virtio` comes after those of
    # `more`, and the system would be looked for on them.
    m = create_machine(
        f"{QEMU}/qemu-system-x86_64 -enable-kvm -cpu host -m 2048 -smp 2 -no-reboot"
        f" -kernel {KERNEL} -initrd {INITRD}"
        " -append 'root=/dev/vda rw console=ttyS0 net.ifnames=0 quiet'"
        f" -drive file={at},if=none,id=own,format=qcow2,cache=writethrough -device virtio-blk-pci,drive=own"
        " -netdev user,id=n -device virtio-net-pci,netdev=n"
        " -virtfs local,path=/nix/store,security_model=none,mount_tag=nix-store,readonly=on"
        f" {more} $QEMU_OPTS",
        name=name,
    )
    machines.append(m)
    return m


def store(m):
    m.wait_until_succeeds("mkdir -p /run/test && { mountpoint -q /nix/store ||"
                          " mount -t 9p -o trans=virtio,version=9p2000.L,ro,msize=262144 nix-store /nix/store; }", timeout=60)


def up(m):
    """Started, with the programs of the test."""
    m.start()
    store(m)
    m.succeed(f"systemd-run --unit=test-registry --collect {REGISTRY}")
    m.wait_until_succeeds(f"{CURL} -sf http://127.0.0.1:5000/v2/", timeout=60)
    m.succeed("mkdir -p /run/test/home; export HOME=/run/test/home TMPDIR=/run/test; " + PUSH)
    m.wait_until_succeeds("systemctl is-system-running | grep -E 'running|degraded'", timeout=180)


def plug(m, at):
    """A disk is connected, as by a cable."""
    m.send_monitor_command(f"drive_add 0 file={at},if=none,id=films,format=qcow2,cache=writethrough")
    m.send_monitor_command("device_add virtio-blk-pci,drive=films,id=films,serial=films")
    m.wait_until_succeeds("test -e /dev/disk/by-id/virtio-films", timeout=30)


def pull(m):
    """And pulled: nobody asked the computer first."""
    m.send_monitor_command("device_del films")
    m.wait_until_fails("test -e /dev/disk/by-id/virtio-films", timeout=60)


def says(m):
    return json.loads(m.succeed("daedalus-agent containers status 2>/dev/null"))


def until(m, what, seconds=180):
    """What the computer tells its home, once `what` is so."""
    last = []

    def well(_):
        # An agent that just started does not answer yet.
        code, said = m.execute("daedalus-agent containers status 2>/dev/null")
        if code != 0:
            return False
        last[:] = [json.loads(said)]
        try:
            return what(last[0])
        except (LookupError, TypeError):
            return False
    try:
        retry(well, timeout_seconds=seconds)
    except Exception:
        print(json.dumps(last, indent=1))
        raise
    return last[0]


def runs(r):
    return any(a["id"] == "shelf" and a["waiting"] is None and all(x["running"] for x in a["runs"]) for a in r[APPS])


def films(r):
    return next(one for one in r["libraries"] if one["app"] == "shelf")


def podman(words):
    return (f"cd / && setpriv --reuid={WHO} --regid={WHO} --clear-groups env USER={WHO} HOME=/var/lib/uru-apps/home "
            f"XDG_RUNTIME_DIR=/run/user/$(id -u {WHO}) podman {words}")


def inside(m, words):
    return m.succeed(podman(f"exec daedalus-shelf.shelf sh -c '{words}'"))


def another_disk():
    m = computer("desk")
    disk = image("films", "30G")
    up(m)
    with subtest("a disk beside the computer's own, and a home that knows it"):
        plug(m, disk)
        m.succeed(
            "mkfs.ext4 -q -L FILMS /dev/disk/by-id/virtio-films",
            "echo 'LABEL=FILMS /mnt/films ext4 nofail,x-systemd.device-timeout=5 0 0' >> /etc/fstab",
            "mkdir -p /mnt/films && systemctl daemon-reload && mount /mnt/films",
            "mkdir -p /opt/daedalus-agent/bin /usr/local/bin",
            f"cp {AGENT} /opt/daedalus-agent/bin/daedalus-agent && chmod 755 /opt/daedalus-agent /opt/daedalus-agent/bin",
            "ln -sf /opt/daedalus-agent/bin/daedalus-agent /usr/local/bin/daedalus-agent",
            "SUDO_USER=ana /opt/daedalus-agent/bin/daedalus-agent install 2>&1",
        )
        m.wait_until_succeeds("timeout 5 daedalus-agent status >/dev/null 2>&1", timeout=60)
        m.succeed("daedalus-agent containers on 2>&1", "su - ana -c 'daedalus-agent home start' 2>&1")
        m.wait_until_succeeds("su - ana -c 'daedalus-agent home' 2>&1", timeout=60)
        seen = until(m, lambda r: len(r["disks"]) == 2)["disks"]
        print(json.dumps(seen, indent=1))
        assert seen[0]["id"] is None and seen[1]["name"] == "FILMS" and seen[1]["why"] is None, seen
        ID = seen[1]["id"]

    site = f"/var/lib/daedalus-agent/home/site/{APPS}"

    def pick():
        """As the home writes it down (agent/src/controller/placed.rs)."""
        row = {"name": "shelf", "on": {"id": "first", "key": "A" * 43, "name": ""},
               "wanted": True, "since": 0, "is": "coming", "disks": {"films": ID}}
        picked = json.dumps(dict(version=2, lists={}, whose=dict(shelf="own"), apps=dict(shelf=row)))
        m.succeed("systemctl stop daedalus-agent",
                  f"mkdir -p {site} && cp -rL {FOLDER} {site}/shelf",
                  f"echo '{picked}' > /var/lib/daedalus-agent/placed.json && sync",
                  "systemctl start daedalus-agent")

    with subtest("its films go on that disk, and what it keeps for itself does not"):
        pick()
        r = until(m, runs, 300)
        assert films(r)["disk"] == ID and films(r)["place"] == f"in {AT}", films(r)
        inside(m, "echo a film > /films/one && sync")
        m.succeed(f"grep -qx 'a film' {AT}/one", f"test -s {OWN}/rows/rows")
        m.fail(f"test -e {OWN}/films")

    with subtest("the disk fills up: said before it is full, and nothing is lost"):
        assert films(r)["room"] == "enough" and films(r)["says"] is None, films(r)
        m.succeed("fallocate -l $(( $(stat -f --format='%a*%S' /mnt/films) - 3*1024*1024*1024 )) /mnt/films/others")
        r = until(m, lambda r: films(r)["room"] == "low")
        print(films(r)["says"])
        assert "GB left on this disk" in films(r)["says"]
        m.succeed("fallocate -l $(( $(stat -f --format='%a*%S' /mnt/films) - 1024*1024*1024 )) /mnt/films/more")
        r = until(m, lambda r: films(r)["room"] == "last")
        # To the last byte, by the app itself, in pieces its small memory holds.
        said = m.execute(podman("exec daedalus-shelf.shelf sh -c 'dd if=/dev/zero of=/films/two bs=16k' 2>&1"))[1]
        assert "No space left" in said, said
        m.succeed(f"grep -qx 'a film' {AT}/one")
        inside(m, "rm /films/two")
        m.succeed("rm /mnt/films/others /mnt/films/more")
        until(m, lambda r: films(r)["room"] == "enough" and runs(r))

    def away(r):
        return films(r)["away"] and not runs(r)

    def nowhere():
        """Nothing was written in the place of the disk, or on the computer's own."""
        m.succeed("mountpoint -q /mnt/films && umount -l /mnt/films; test -z \"$(ls -A /mnt/films)\"")
        m.fail(f"test -e {OWN}/films")
        names = m.succeed(podman("ps --format '{{.Names}}'"))
        assert "shelf" not in names, names

    with subtest("pulled while the app runs: it stops, and writes nowhere else"):
        pull(m)
        r = until(m, away)
        print([a["waiting"] for a in r[APPS]])
        assert films(r)["free"] is None
        nowhere()

    def back():
        plug(m, disk)
        # Where no desktop does it, the person does.
        m.succeed("mountpoint -q /mnt/films || mount /mnt/films")
        until(m, runs, 300)
        m.succeed(f"grep -qx 'a film' {AT}/one")
        inside(m, "grep -qx \"a film\" /films/one")

    with subtest("put back, the app is back by itself"):
        back()

    with subtest("started without it: the app waits, and the computer does not"):
        m.crash()
        up(m)
        until(m, away)
        nowhere()
        back()

    with subtest("its data is deleted: the films stay, and are found again"):
        m.succeed(f"rm -r {site}/shelf", "systemctl restart daedalus-agent")
        until(m, lambda r: r[APPS] == [])
        print(m.succeed("daedalus-agent containers remove shelf everything 2>&1"))
        r = until(m, lambda r: films(r)["left"])
        print(films(r))
        m.fail(f"test -e {OWN}/rows/rows")
        m.succeed(f"grep -qx 'a film' {AT}/one")
        pick()
        until(m, runs, 300)
        inside(m, "grep -qx \"a film\" /films/one")
        m.succeed(f"test -s {OWN}/rows/rows")
    m.crash()


def a_macs_disk():
    data = image("data", "16G", "raw")
    m = computer("mac", f"-drive file={data},if=none,id=data,format=raw,cache=writethrough,discard=unmap"
                        " -device virtio-blk-pci,drive=data,serial=data")
    where = "/var/lib/uru-apps"
    unit = "var-lib-uru\\\\x2dapps.mount"
    held = f"{where}/home/held-back"

    def size(now=f"stat -f --format='%b*%S' {where}"):
        return int(m.succeed(f"echo $(( $({now}) ))"))

    def whole():
        m.succeed(f"cd {where}/home && sha256sum --quiet -c sums")

    def start():
        """By hand, so that the power can go while it grows."""
        m.start()
        store(m)
        m.succeed(f"grep -q virtio-data /etc/fstab || echo '{FSTAB}' | sed 's/noatime/noauto,noatime/' >> /etc/fstab",
                  f"mkdir -p {where}", "systemctl daemon-reload", "sync")

    def ready():
        """As a start of the small Linux: nothing runs there before it has grown
        (local-fs.target waits for it). One cut short has a rest to grow."""
        m.succeed(f"systemctl start {unit} 'systemd-growfs@var-lib-uru\\x2dapps.service'", timeout=120)

    def longer(gb):
        """What helper.swift does, with the Linux off."""
        os.truncate(data, gb * GB)

    with subtest("made as today, with what apps keep"):
        start()
        m.succeed(f"systemctl start {unit}", f"mkdir {where}/home",
                  f"cd {where}/home && for i in $(seq 200); do head -c $((i * 20000)) /dev/urandom > f$i; done"
                  " && sha256sum f* > sums && sync")
        print("16 GB,", os.stat(data).st_blocks * 512 // 1000000, "MB really taken")
        m.crash()

    with subtest("it grows to the size of the Mac's disk, and the power goes while it does"):
        was = 16
        for gb, moments in [(228, [0.05, 0.3]), (926, [0.1, 0.3]), (3722, [0.1, 0.3, 0.6, 1.0, 1.5, 7, 7])]:
            longer(gb)
            for moment in moments:
                start()
                m.succeed(f"systemctl start --no-block {unit}")
                time.sleep(moment)
                # Cut after 5 s, the journal has a part of the growth (NOTES.md there).
                m.fail("dmesg | grep 'kernel BUG'")
                m.crash()
            start()
            ready()
            m.fail("dmesg | grep 'kernel BUG'")
            m.succeed(f"test $(stat -f --format=%b {where}) -gt $(( {gb} * 262144 * 97 / 100 ))")
            whole()
            print(f"{was} to {gb} GB,", os.stat(data).st_blocks * 512 // 1000000, "MB really taken")
            was = gb
            m.crash()

    with subtest("apps get what the Mac has free and no more, and the power goes while that changes"):
        start()
        ready()
        free = f"stat -f --format='%a*%S' {where}"
        # The commands of node/containers/ballast.rs, for 200 GB, 40 GB and none.
        for gb in [200, 40, 0, 200]:
            now = int(m.succeed(f"find {where}/home -maxdepth 1 -name held-back -printf %b").strip() or 0) * 512
            want = now + size(free) - max(gb * GB, SPARE)
            how = f"truncate -s {want} {held}" if want < now else f"fallocate -l {want} {held}"
            for moment in [0.02, 0.2]:
                m.succeed(f"systemd-run --collect sh -c '{how}'")
                time.sleep(moment)
                m.crash()
                start()
                ready()
                whole()
            m.succeed(how, "sync")
            left = size(free)
            print(f"{gb} GB for apps: {left / GB:.2f} GB,", os.stat(data).st_blocks * 512 // 1000000, "MB really taken")
            assert SPARE // 4 < left and abs(left - gb * GB) < GB // 4, left

    with subtest("what apps delete, the Mac has again"):
        print(m.succeed("PATH=$PATH:/sbin dumpe2fs -h /dev/disk/by-id/virtio-data 2>/dev/null | grep -E '^(Reserved )?[Bb]lock count'"))
        before = os.stat(data).st_blocks * 512
        m.succeed(f"head -c 2000000000 /dev/urandom > {where}/home/film && sync")
        written = os.stat(data).st_blocks * 512
        m.succeed(f"rm {where}/home/film && sync")
        retry(lambda _: os.stat(data).st_blocks * 512 < before + 200_000_000, timeout_seconds=60)
        print(before // 1000000, "MB, then", written // 1000000, "MB, then", os.stat(data).st_blocks * 512 // 1000000, "MB")
        whole()
        m.succeed(f"systemctl stop {unit}", "e2fsck -fn /dev/disk/by-id/virtio-data")
    m.crash()


try:
    a_macs_disk()
    another_disk()
finally:
    # The driver waits for ever for a computer it did not start by itself.
    for m in machines:
        if m.booted:
            m.crash()
