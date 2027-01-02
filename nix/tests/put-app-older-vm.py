# What put-app-older-vm.nix asks of the app that is on studio by then.
TABLE = "/etc/nixos/site/homes.json"
HERE = {"computer": ID, "number": 2}
# One that needs no internet, which this computer cannot see to.
SHUT = "memos"


def table():
    return json.loads(home.succeed(f"cat {TABLE}"))["rows"]


def lives_there():
    """The home says it on its page, and in its settings, committed."""
    its = [row for thing, row in table().items() if thing.startswith(f"app/{APP}#")]
    assert its == [HERE], table()
    clean = f"su - {USER} -c 'git -C /etc/nixos status --porcelain -- site/homes.json'"
    assert home.succeed(clean).strip() == ""
    on = {c["id"]: [a["app"] for a in c["apps"]] for c in value("homes.list")["computers"]}
    assert APP in on[ID] and APP not in on[None], on


with subtest("the older computer has it, and the home wrote that down"):
    assert studio.succeed("daedalus-agent version").strip() == "daedalus-agent 0.51.0"
    lives_there()

with subtest("an app it cannot hold back from the internet is not put there, and it says why"):
    assert value("apps.put", {"app": SHUT, "computer": ID, "values": {}})["ok"]

    def refused(_):
        its = [r for r in value("apps.placed") if r["app"] == SHUT]
        return bool(its) and its[0]["is"] == "stuck" and its[0]
    retry(refused, timeout_seconds=60)
    why = json.dumps(refused(None))
    assert "needs no internet" in why and "Update Daedalus there" in why, why
    assert there() == NAMES, there()
    did = value("apps.take_off", {"app": SHUT, "delete": True})
    assert did["ok"], did
    # Its row in the table stays, for the number in it (homes.rs); nothing else of it does.
    retry(lambda _: [r["app"] for r in value("apps.placed")] == [APP], timeout_seconds=60)
    lives_there()

with subtest("it is updated: the app goes on, with what it kept"):
    studio.succeed("systemctl stop agent; rm /var/lib/older; systemctl start agent")
    studio.wait_until_succeeds("daedalus-agent status", timeout=60)
    stands("runs")
    assert there() == NAMES, there()
    opens()
    assert kept()

with subtest("it is put there once more, and never moved"):
    put()
    stands("runs")
    opens()
    assert kept()
    lives_there()

with subtest("a table nobody can read stops nothing that runs, and starts nothing"):
    home.succeed(f"cp -p {TABLE} /tmp/table; echo '{{' > {TABLE}")
    assert value("homes.list")["problem"]
    opens()
    said = value("apps.put", {"app": APP, "computer": ID, "values": {}})
    assert not said["ok"] and "cannot be read" in said["reason"], said
    home.succeed(f"cp -p /tmp/table {TABLE}")
    lives_there()
