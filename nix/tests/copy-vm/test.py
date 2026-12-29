import json
from types import SimpleNamespace

WHO = "uru-apps"
BASE = "/var/lib/uru-apps"
NAME = "daedalus-notes.database"
FIRST = "3|a,b,c"


def podman(words):
    return (f"cd / && setpriv --reuid={WHO} --regid={WHO} --clear-groups env HOME={BASE}/home "
            f"XDG_RUNTIME_DIR=/run/user/$(id -u {WHO}) podman {words}")


def sql(words):
    return podman(f"exec {NAME} psql -h /tmp -qAt -v ON_ERROR_STOP=1 -c \"{words}\" postgres")


def contain(words):
    return f"daedalus-agent containers {words}"


def status(m):
    return json.loads(m.succeed(contain("status")), object_hook=lambda d: SimpleNamespace(**d))


def later(m, plan):
    m.succeed(f"systemd-run --unit=asked --collect $(command -v daedalus-agent) containers apply {plan}")


def at_once(m, seen):
    """Goes on within milliseconds of `seen`: the moment is short."""
    m.succeed(f"end=$(( $(date +%s) + 120 )); until {seen}; do test $(date +%s) -lt $end || exit 1; done 2>/dev/null")


def cut(m):
    m.crash()
    m.start()
    m.wait_for_unit("multi-user.target")


def settled(m):
    m.wait_until_succeeds(contain("status"), timeout=120)

    def well(_):
        s = status(m)
        runs = [r.running for a in s.apps for r in a.runs]
        return not s.problem and not s.doing and runs and all(runs)

    retry(well, timeout_seconds=240)


def modes(m):
    """Who has each file of the app and who may read it."""
    lines = m.succeed(f"cd {ROWS} && find . -printf '%P %U:%G %m\\n'").splitlines()
    return dict(line.split(" ", 1) for line in lines)


def first(m):
    """The first version runs, on all it had, and no copy is left."""
    m.wait_until_succeeds(sql("select 1"), timeout=120)
    image = m.succeed(podman(f"container inspect --format '{{{{.ImageName}}}}' {NAME}"))
    assert image.strip().split("@")[1] in open(V1).read(), image
    said = m.succeed(sql("select count(*), string_agg(note, ',' order by id) from notes")).strip()
    assert said == FIRST, said
    now = modes(m)
    assert all(now[f] == was[f] for f in was if f in now)
    assert m.succeed(f"sha256sum < {ROWS}/pad") == pad
    assert m.succeed(f"ls -A {BEFORE}").split() == [], m.succeed(f"ls -lA {BEFORE}")
    m.fail("ps ax | grep -v grep | grep -E 'cp --archive'")


for m in [atonce, slowly]:
    m.wait_for_unit("images-are-here.service")
    m.wait_until_succeeds(contain("on"), timeout=60)
    with subtest(f"{m.name}: the first version, with something to keep"):
        m.succeed(contain(f"apply {V1}"))
        ROWS = m.succeed(f"find {BASE} -type d -name rows").strip()
        BEFORE = ROWS.removesuffix("rows") + ".before"
        m.wait_until_succeeds(sql("select 1"), timeout=60)
        m.succeed(sql("insert into notes (note) values ('a'), ('b'), ('c')"))
        m.succeed(podman(f"exec {NAME} dd if=/dev/urandom of=/data/pad bs=1M count=1500 status=none"))
        pad = m.succeed(f"sha256sum < {ROWS}/pad")
        was = modes(m)
        assert was["PG_VERSION"].endswith(" 600") and was[""].endswith(" 700"), was

    with subtest(f"{m.name}: a version that changes it and stops: all is as it was"):
        said = m.fail(contain(f"apply {V3} 2>&1"))
        assert "runs again, with everything as it was" in said and "it cannot start here" in said, said
        first(m)

    if m is slowly:
        with subtest(f"{m.name}: the power goes while it is copied"):
            later(m, V3)
            at_once(m, f"find {BEFORE} -name rows | grep -q .")
            cut(m)
            settled(m)
            first(m)

        with subtest(f"{m.name}: the agent is killed while it is copied, and what it asked for goes too"):
            later(m, V3)
            at_once(m, f"find {BEFORE} -name rows | grep -q .")
            m.succeed("systemctl kill --signal=KILL --kill-whom=main agent")
            m.wait_until_succeeds("systemctl is-active agent", timeout=60)
            settled(m)
            first(m)

        with subtest(f"{m.name}: the power goes while the new version changes it"):
            later(m, V2)
            m.wait_until_succeeds(sql("select count(body) from notes"), timeout=120)
            m.succeed(f"test $(stat -c %a:%u {BEFORE}) = 700:$(id -u {WHO})")
            m.fail(f"setpriv --reuid=nobody --clear-groups ls {BEFORE}")
            cut(m)
            settled(m)
            first(m)

        with subtest(f"{m.name}: the power goes while the copy goes back"):
            later(m, V3)
            at_once(m, "grep -rqs '\"stage\": *\"back\"' /var/lib/daedalus-agent --include=state.json")
            cut(m)
            settled(m)
            first(m)

        with subtest("no room for a copy: it says so and touches nothing"):
            free = int(m.succeed(f"df -B1 --output=avail {BASE} | tail -1"))
            m.succeed(f"fallocate -l {free - 2_800_000_000} {BASE}/full")
            ran = m.succeed(podman(f"container inspect --format '{{{{.State.Pid}}}}' {NAME}"))
            said = m.fail(contain(f"apply {V2} 2>&1"))
            assert "so a copy is made first" in said and "Make room, and try again. Nothing was started." in said, said
            assert m.succeed(podman(f"container inspect --format '{{{{.State.Pid}}}}' {NAME}")) == ran
            first(m)
            m.succeed(f"rm {BASE}/full")

    with subtest(f"{m.name}: the new version runs; a person goes back, told what is lost"):
        free = int(m.succeed(f"sync -f {BASE}; df -B1 --output=avail {BASE} | tail -1"))
        print(m.succeed(contain(f"apply {V2}")))
        took = free - int(m.succeed(f"sync -f {BASE}; df -B1 --output=avail {BASE} | tail -1"))
        print(f"the copy took {took // 1_000_000} MB of the disk")
        assert (took < 1_000_000_000) == (m is atonce), took
        assert m.succeed(sql("select string_agg(body, ',' order by id) from notes")).strip() == "A,B,C"
        copy = status(m).apps[0].copy
        assert copy.bytes > 1_500_000_000, copy
        m.succeed(sql("insert into notes (body) values ('later')"))
        cut(m)
        settled(m)
        m.wait_until_succeeds(sql("select 1"), timeout=60)
        assert m.succeed(sql("select count(*) from notes")).strip() == "4"
        said = m.fail(contain("undo notes 2>&1"))
        assert "what was saved in it since then is lost" in said, said
        assert m.succeed(sql("select count(*) from notes")).strip() == "4"
        m.succeed(contain("undo notes with-copy"))
        first(m)

    m.shutdown()
