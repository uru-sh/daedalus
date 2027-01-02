# The app of put-app-vm.nix and real-life-vm.nix: one with a database and a secret.
APP = "memos"
NAME = "Memos"
NAMES = ["daedalus-memos.database", "daedalus-memos.memos"]
HEALTH = "/healthz"


def sql(words):
    return studio.succeed(podman(f"exec {NAMES[0]} psql -U memos -d memos -tAc {shlex.quote(words)}")).strip()


def mark():
    sql("create table the_test as select 1")


def kept():
    """What this test wrote in its database, which no other has."""
    return sql("select count(*) from the_test") == "1"
