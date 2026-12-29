def podman(words):
    return as_apps(f"podman {words}")


def ask(words):
    return machine.succeed(podman(words)).strip()


def pid(name):
    return ask("container inspect --format '{{.State.Pid}}' " + name)


def on(name):
    return sorted(ask("container inspect --format '{{range $n, $_ := .NetworkSettings.Networks}}{{$n}} {{end}}' " + name).split())


def at(name, net):
    return ask("container inspect --format '{{(index .NetworkSettings.Networks \"" + net + "\").IPAddress}}' " + name)


def visits(who, to):
    return machine.execute(podman(f"exec {who} wget -q -T 4 -O /dev/null http://{to}"))[0] == 0


def knows(who, name):
    return machine.execute(podman(f"exec {who} nslookup -type=a {name}"))[0] == 0


def runs(name):
    machine.wait_until_succeeds(podman(f"exec {name} wget -q -T 4 -O /dev/null http://127.0.0.1:8080"), timeout=300)


def switch(to):
    code, said = machine.execute(f"{BASE}{to}/bin/switch-to-configuration test 2>&1", timeout=600)
    assert code == 0, said


start_all()
outside.wait_for_unit("nginx.service")
machine.wait_for_unit("multi-user.target")
BASE = machine.succeed("readlink -f /run/current-system").strip()
OUTSIDE = outside.succeed("ip -4 -o addr show eth1").split("inet ")[1].split("/")[0]
runs("traefik")
runs("quiet")

with subtest("a closed app has its own network, the door and the sign-in"):
    machine.wait_until_succeeds(podman("exec traefik wget -q -T 4 -O /dev/null http://quiet:8080"), timeout=60)
    assert on("quiet") == ["own-quiet-net"], on("quiet")
    assert at("traefik", "own-quiet-net") == DOOR
    assert DOOR in ask(f"exec quiet nslookup -type=a {SIGN_IN}")
    assert visits("quiet", f"{SIGN_IN}:8080")

with subtest("and nothing outside"):
    ask(f"run -d --name plain --network traefik-net {IMAGE} page")
    runs("plain")
    assert visits("plain", OUTSIDE), "nothing can reach outside, so this sees nothing"
    assert not visits("quiet", OUTSIDE)
    rules = ask("unshare --rootless-netns ip rule list")
    assert f"to {DOOR.rsplit('.', 1)[0]}.0/24 unreachable" in rules, rules

with subtest("an app that comes is at the door, and the door was not started again"):
    door, before = pid("traefik"), pid("quiet")
    switch("/specialisation/both")
    runs("board")
    machine.wait_until_succeeds(podman("exec traefik wget -q -T 4 -O /dev/null http://board:8080"), timeout=60)
    assert (pid("traefik"), pid("quiet")) == (door, before)
    assert on("board") == ["out-board-net", "own-board-net", "parts-board-net"], on("board")
    assert visits("board", OUTSIDE)

with subtest("no app reaches another, by its name or its address"):
    quiet = at("quiet", "own-quiet-net")
    for who in ["board", "plain"]:
        assert not knows(who, "quiet")
        assert not visits(who, f"{quiet}:8080")
    assert not knows("quiet", "board")
    for net in on("board"):
        for who in ["quiet", "plain"]:
            assert not visits(who, f"{at('board', net)}:8080"), (who, net)

with subtest("the door that starts again is at every app"):
    machine.succeed("systemctl restart podman-traefik")
    runs("traefik")
    assert on("traefik") == ["own-board-net", "own-quiet-net", "traefik-net"], on("traefik")
    assert at("traefik", "own-quiet-net") == DOOR
    for app in ["quiet", "board"]:
        assert visits("traefik", f"{app}:8080")

with subtest("and after the power went"):
    ask("rm --force --time=0 plain")
    machine.succeed("sync")
    machine.crash()
    machine.start()
    machine.wait_for_unit("multi-user.target")
    runs("quiet")
    machine.wait_until_succeeds(podman("exec traefik wget -q -T 4 -O /dev/null http://quiet:8080"), timeout=120)
    assert not visits("quiet", OUTSIDE)

with subtest("an app that goes takes its network at the door's next start"):
    switch("/specialisation/both")
    runs("board")
    door = pid("traefik")
    switch("/specialisation/one")
    assert pid("traefik") == door
    assert visits("traefik", "board:8080")
    machine.succeed("systemctl restart podman-traefik")
    runs("traefik")
    assert "own-quiet-net" not in ask("network ls --format '{{.Name}}'").split()
    assert visits("traefik", "board:8080")
