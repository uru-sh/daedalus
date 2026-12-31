import shlex
import time

BASE = "/home/alice/app-db"


def alice(command, ok=True):
    line = f"su -l alice -c {shlex.quote('export XDG_RUNTIME_DIR=/run/user/1000; ' + command)}"
    return machine.succeed(line).strip() if ok else machine.execute(line + " 2>&1")


def ask(app, base, sql, ok=True):
    """`sql` in `base` as `app`, over its own network with its own password."""
    url = f"postgresql://{app}@pg:5432/{base}?connect_timeout=5"
    return alice(
        f"podman run --rm --network app-{app} --env-file {BASE}/{app}/client postgres:test "
        f"psql -X -tA -v ON_ERROR_STOP=1 {shlex.quote(url)} -c {shlex.quote(sql)}",
        ok,
    )


def refused(app, base, sql, why):
    status, said = ask(app, base, sql, ok=False)
    assert status != 0 and why in said, f"{app} in {base}: {status} {said}"


def comes(app):
    alice(
        f"APP_NAME={app} EXTRA_DBS= EXTENSIONS= COLLATION=default ENV_BASE={BASE} "
        f"CLUSTER_ENV={BASE}/cluster/env APP_ENV_FILE={BASE}/{app}/env "
        "OPERATOR_USER=alice OPERATOR_GROUP=users DB_HOST=pg DB_PORT=5432 bootstrap"
    )
    alice(f"sed -n 's/^POSTGRES_PASSWORD=/PGPASSWORD=/p' {BASE}/{app}/env >{BASE}/{app}/client")
    alice(f"podman network create app-{app} && podman network connect --alias pg app-{app} pg")


def born():
    return alice("podman inspect -f '{{.State.Pid}} {{.State.StartedAt}} {{.RestartCount}}' pg")


def found(what):
    print(f"FOUND {what}")


machine.wait_for_unit("multi-user.target")
machine.wait_for_file("/run/user/1000/bus")
alice(f"podman load -q -i {IMAGE}")
alice(
    f"install -d -m 0700 {BASE}/cluster && podman network create own && "
    f"(echo -n POSTGRES_PASSWORD=; openssl rand -hex 16) >{BASE}/cluster/env"
)
alice(f"podman run -d --name pg --restart=always --network own --env-file {BASE}/cluster/env postgres:test")
machine.wait_until_succeeds(
    "su -l alice -c 'XDG_RUNTIME_DIR=/run/user/1000 podman exec pg pg_isready -h pg -U postgres'"
)

with subtest("an app's network is joined while Postgres runs"):
    was = born()
    comes("notes")
    ask("notes", "notes", "create table secret (line text); insert into secret values ('mine')")
    # Somebody is in the middle of something as the next one comes.
    alice(
        f"podman run -d --name busy --network app-notes --env-file {BASE}/notes/client postgres:test "
        "psql -X -tA -v ON_ERROR_STOP=1 postgresql://notes@pg/notes "
        "-c 'select pg_sleep(20)' -c \"select 'still there'\""
    )
    comes("board")
    ask("board", "board", "create table own (line text)")
    assert born() == was, f"it was started again: {was} and then {born()}"
    assert alice("podman wait busy") == "0", alice("podman logs busy 2>&1")
    assert "still there" in alice("podman logs busy")
    found("a network joined: the same process, and an open question was answered")

with subtest("an app at another's database"):
    refused("board", "notes", "select 1", "permission denied for database")
    assert ask("notes", "notes", "select line from secret") == "mine"
    # The other's password is not in the way in either.
    status, said = alice(
        f"podman run --rm --network app-board --env-file {BASE}/board/client postgres:test "
        "psql -X -tA 'postgresql://notes@pg:5432/notes' -c 'select 1'",
        ok=False,
    )
    assert status != 0 and "password authentication failed" in said, said
    refused("board", "board", "create role more", "permission denied")
    refused("board", "board", "create database more", "permission denied")
    refused("board", "board", "select pg_read_file('/etc/passwd')", "permission denied")
    refused("board", "board", "select pg_database_size('notes')", "permission denied")
    refused("board", "board", "select rolpassword from pg_authid", "permission denied")
    refused("board", "board", "copy own from program 'id'", "permission denied")

with subtest("what it still sees"):
    names = ask("board", "board", "select string_agg(datname, ' ' order by datname) from pg_database")
    assert "notes" in names.split(), names
    found(f"the names of all databases: {names}")
    roles = ask("board", "board", "select string_agg(rolname, ' ') from pg_roles where rolcanlogin")
    assert "notes" in roles.split(), roles
    found(f"the names of all accounts: {roles}")
    alice(
        f"podman run -d --name asks --network app-notes --env-file {BASE}/notes/client postgres:test "
        "psql -X postgresql://notes@pg/notes -c \"select 'private', pg_sleep(600)\""
    )
    seen = "select count(*) from pg_stat_activity where usename = 'notes'"
    for _ in range(30):
        if ask("board", "board", seen) != "0":
            break
        time.sleep(1)
    row = ask(
        "board", "board", "select usename, datname, query from pg_stat_activity where usename = 'notes'"
    )
    assert "notes" in row and "private" not in row, row
    found(f"that another is connected, and not what it asks: {row}")
    # Postgres's own database is open to every account; ours is not closed to it.
    status, said = ask("board", "postgres", "select 1", ok=False)
    found(f"the database called postgres: {'open' if status == 0 else said}")
    refused("board", "postgres", "create table public.here (x int)", "permission denied")

with subtest("one process is killed"):
    was = born()
    # Work that is not on the disk in its place yet.
    ask("board", "board", "insert into own select repeat('x', 200) from generate_series(1, 200000)")
    # Asked from inside: a new container for each question would be the time.
    look = "podman exec pg psql -h /var/run/postgresql -U postgres -qtAc 'select 1' 2>/dev/null"
    killed = machine.succeed("pgrep -f 'postgres: notes notes .*SELECT' | head -n 1").strip()
    machine.succeed(f"kill -9 {killed}")
    start = time.monotonic()
    # Twice: the first may be answered before the others are told to go.
    machine.sleep(0.2)
    while alice(look, ok=False)[0] != 0:
        assert time.monotonic() - start < 60, "it did not come back"
    took = time.monotonic() - start
    assert born() == was, "the whole container was started again"
    log = alice("podman logs pg 2>&1")
    assert "all server processes terminated; reinitializing" in log, log[-3000:]
    found(f"it answers again after {took:.1f} s; every app's connections were cut")
    assert ask("board", "board", "select count(*) from own") == "200000"
    assert ask("notes", "notes", "select line from secret") == "mine"
    assert alice("podman wait asks") != "0", "the killed one's question was answered"
