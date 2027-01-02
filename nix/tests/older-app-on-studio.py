# The app of put-app-older-vm.nix: one that a computer with an older Daedalus can have. The
# app of put-app-vm.nix is not: its database needs no internet, and they cannot hold it back.
APP = "myspeed"
NAME = "MySpeed"
NAMES = [f"daedalus-{APP}.{APP}"]
HEALTH = "/favicon.ico"
MARK = f"/{APP}/data/the_test"


def mark():
    studio.succeed(podman(f"exec {NAMES[0]} touch {MARK}"))


def kept():
    """What this test wrote in its folder, which no other has."""
    return studio.execute(podman(f"exec {NAMES[0]} test -e {MARK}"))[0] == 0
