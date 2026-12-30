# A home on a server and a computer beside it, studio (machines-vm.nix): what a person
# asks the home in a browser, the first owner, and the computer let in.
import json
import shlex

PASSWORD = "a long enough passphrase"
cookie = None


def ask(path, body=None):
    """A request of the owner's browser to the home."""
    more = f"-H {shlex.quote('cookie: ' + cookie)} " if cookie else ""
    if body is not None:
        more += f"--data {shlex.quote(json.dumps(body))} "
    return home.succeed(
        f"setpriv --reuid={USER} --regid=users --clear-groups curl -sS -i --max-time 30 "
        f"--unix-socket /run/daedalus-web/web.sock -H 'host: {SITE}' -H 'origin: https://{SITE}' "
        f"-H 'sec-fetch-site: same-origin' -H 'content-type: application/json' {more} http://{SITE}{path}"
    ).replace("\r", "")


def value(id, data=None):
    out = ask(f"/operations/{id}", {
        "id": id, "version": 1, "revision": REVISION,
        "requestId": "00000000-0000-4000-8000-000000000001", "input": data})
    head, body = out.split("\n\n", 1)
    assert " 200" in head.split("\n", 1)[0], out
    return json.loads(body)["value"]


def up():
    home.wait_for_unit("daedalus-controller")
    home.wait_until_succeeds(
        f"setpriv --reuid={USER} --regid=users --clear-groups curl -sS --unix-socket /run/daedalus-web/web.sock"
        f" -H 'host: {SITE}' http://{SITE}/access/api/session", timeout=60)


with subtest("the first owner signs in, and lets the computer in"):
    up()
    code = home.succeed(f"su - {USER} -c daedalus-access-setup").strip().split("\n")[-1].strip()
    out = ask("/access/api/setup", {"code": code, "username": "alice", "password": PASSWORD})
    assert " 200" in out.split("\n", 1)[0], out
    cookie = next(l for l in out.split("\n") if l.lower().startswith("set-cookie:")).split(":", 1)[1].split(";")[0].strip()
    key = value("machine.list")["controller"]["fingerprint"]
    studio.wait_until_succeeds("daedalus-agent status", timeout=60)
    print(studio.succeed(f"daedalus-agent pair --key {key} --at home:{PORT}"))

    def waiting():
        return [m["pending"] for m in value("machine.list")["machines"] if m["pending"]]

    retry(lambda _: waiting() != [], timeout_seconds=60)
    new = waiting()[0]
    ID = new["id"]
    out = ask("/access/api/machine/approve", {"id": ID, "publicKey": new["public_key"], "password": PASSWORD})
    assert " 200" in out.split("\n", 1)[0], out
    retry(lambda _: any(n["id"] == ID and n["connected"] for n in value("machines.machine_nodes")), timeout_seconds=60)
