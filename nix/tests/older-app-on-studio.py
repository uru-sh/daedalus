# The app of put-app-older-vm.nix: one that a computer with an older Daedalus can have. The
# app of put-app-vm.nix is not: its database needs no internet, and they cannot hold it back.
APP = "metube"
NAME = "MeTube"
NAMES = [f"daedalus-{APP}.{APP}"]
HEALTH = "/favicon.ico"


def mark():
    studio.succeed(podman(f"exec -w /downloads {NAMES[0]} touch the_test"))


def kept():
    """What this test wrote in its folder, which no other has."""
    return studio.execute(podman(f"exec -w /downloads {NAMES[0]} test -e the_test"))[0] == 0
