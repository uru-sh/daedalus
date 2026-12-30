import re

LOOKS = "/var/tmp/looks"
WHAT = ["disk", "written", "jobs", "accounts", "programs", "mounts", "firewall", "network"]
# What the app kept, and the key that opens it.
KEPT = re.compile(r"^(?!.*/cache/).*/(rows|shelf)(/|$)")
# What the system itself writes while it runs.
SYSTEM = re.compile(r" /var/(log|cache|tmp)(/|$)| /var/lib/(systemd|nixos|lastlog)(/|$)| /root/|\.pwd\.lock$")


def podman(words, tool="podman"):
    return as_apps(f"{tool} {words}")


def look(name):
    machine.succeed(f"bash {LIST} {LOOKS}/{name}")
    # Each switch writes these two in another order and starts the persons' jobs again.
    machine.succeed(
        f"cd {LOOKS}/{name} && sed -i '/ .etc.sub[ug]id$/d' written && sed -i 's/ --deserialize=[0-9]*//' programs"
    )


def switch(to):
    print(machine.succeed(f"{to}/bin/switch-to-configuration test 2>&1", timeout=600))


def is_in():
    switch(f"{base}/specialisation/shelf")
    machine.wait_until_succeeds(podman("exec shelf wget -qO- http://127.0.0.1:5432/rows"), timeout=300)
    return machine.succeed(f"cat {ROWS}/rows")


with subtest("a home, with an app of its own"):
    machine.wait_for_unit("multi-user.target")
    machine.wait_until_succeeds(podman(f"network exists {NET}"), timeout=240)
    ask(f"run -d --name other --network {NET} {IMAGE} silent")
    base = machine.succeed("readlink -f /run/current-system").strip()
    # What a first switch and a first container write, whoever's they are.
    switch(base)
    ask(f"run --rm --entrypoint '[\"true\"]' {IMAGE}")
    ask("secret ls")
    look("without")

with subtest("a folder nobody has heard of is put in, and runs"):
    row = is_in()
    assert row and there() == ["other", "shelf"], there()

with subtest("taken out, it leaves what it kept and nothing else"):
    switch(base)
    assert there() == ["other"], there()
    look("taken")
    said = machine.succeed(
        f"cd {LOOKS}; for w in {' '.join(WHAT)}; do {{ diff without/$w taken/$w || true; }} | sed -n \"s,^[<>] ,$w & ,p\"; done"
    )
    left = [line for line in said.splitlines() if not KEPT.search(line) and not SYSTEM.search(line)]
    assert left == [], "\n".join(left)

with subtest("put back, it finds what it kept"):
    assert is_in() == row
