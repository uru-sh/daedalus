# How the tests with an app on studio begin (put-app-vm.nix, real-life-vm.nix,
# put-app-older-vm.nix), after the file that says which app it is: a home, a computer that
# joined it, and the app that a person put there.
WHO = "uru-apps"
APPS_HOME = "/var/lib/uru-apps/home"
DATA = f"/var/lib/uru-apps/apps/{APP}"
SECRETS = f"find /var/lib/uru-apps /var/lib/daedalus-agent -path '*secret*' -type f | grep {APP}"


def podman(words):
    return (f"cd / && setpriv --reuid={WHO} --regid={WHO} --clear-groups env USER={WHO} HOME={APPS_HOME} "
            f"XDG_RUNTIME_DIR=/run/user/$(id -u {WHO}) podman {words}")


def there():
    return sorted(studio.succeed(podman("ps --format '{{.Names}}'")).split())


def put():
    """Taken at once, but in the seconds after it was deleted there: the computer's
    last word still names it."""
    def taken(_):
        did = value("apps.put", {"app": APP, "computer": ID, "values": {}})
        assert did["ok"] or "runs on studio already" in did["reason"], did
        return did["ok"]
    retry(taken, timeout_seconds=30)


def off(delete):
    did = value("apps.take_off", {"app": APP, "delete": delete})
    assert did["ok"], did


def row():
    return next((p for p in value("apps.placed") if p["app"] == APP), None)


def stands(how, timeout=300):
    """Until it stands so; every change on the way is printed."""
    last = []

    def well(_):
        r = row()
        if [r] != last:
            last[:] = [r]
            print(r)
        return (r and r["is"]) == how
    retry(well, timeout_seconds=timeout)
    return last[0]


def opens():
    studio.wait_until_succeeds(f"curl --silent --fail --max-time 10 http://{APP}.localhost{HEALTH}", timeout=120)


def choice(app=APP):
    all = value("apps.places", {"app": app})["computers"]
    return next((c for c in all if c["id"] == ID), {"why": "not there yet", "reached": False})


with subtest("nothing runs there before its owner lets it"):
    studio.wait_for_unit("images-are-here.service")
    studio.wait_until_succeeds("daedalus-agent containers status", timeout=60)
    retry(lambda _: "run apps" in (choice()["why"] or "").lower(), timeout_seconds=150)
    studio.succeed("daedalus-agent containers on")
    retry(lambda _: choice()["why"] is None and choice()["reached"], timeout_seconds=150)

with subtest(f"Run {NAME} on studio"):
    put()
    r = stands("runs")
    assert r["computerName"] == "studio" and r["data"], r
    assert there() == NAMES, there()

with subtest("it opens by its name"):
    opens()
    page = studio.succeed(f"curl --silent --fail http://{APP}.localhost/")
    assert "<title>" in page and NAME in page, page

    def addresses():
        front = (value("machine.report", {"id": ID})["status"].get("front") or {}).get("apps", [])
        return [a["address"] for a in front if a["id"] == APP]

    retry(lambda _: addresses() == [f"http://{APP}.localhost"], timeout_seconds=150)
    mark()
    assert kept()
