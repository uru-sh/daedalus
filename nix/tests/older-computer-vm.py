# What older-computer-vm.nix asks, after home-and-studio.py. The models of the
# computer answer before, while and after it is updated. Until then its questions can
# be read on the home's network; from then on never again, not even if it goes back.
import time

RELEASED = "daedalus-agent 0.50.0"
QUESTION, ANSWER = "forty-two herons by the river", "This is studio"
BODY = {"model": "herons", "messages": [{"role": "user", "content": QUESTION}]}
CONFIG = "/var/lib/daedalus-agent/config.toml"


def runs():
    return studio.succeed("daedalus-agent version").strip()


def question():
    """As the gateway asks a name that this computer answers for."""
    return home.execute(
        f"word=$(cat $(find {KEYS} /home /var/lib -name models-key 2>/dev/null | head -1)); "
        f"setpriv --reuid={GATEWAY} --regid=nogroup --clear-groups curl -sS --max-time 30 "
        "--unix-socket /run/test-models/models.sock -H \"authorization: Bearer $word\" "
        f"-H 'content-type: application/json' --data {shlex.quote(json.dumps(BODY))} "
        "http://models.test/herons/v1/chat/completions")[1]


def answers(within=120):
    begun, last = time.monotonic(), [None]

    def there(_):
        said = question()
        if said != last[0]:
            print("SAID", said[:300])
        last[0] = said
        return ANSWER in said

    try:
        retry(there, timeout_seconds=within)
    except Exception:
        print("LOG", studio.execute("tail -n 40 /var/lib/daedalus-agent/logs/agent.log*")[1])
        raise
    return round(time.monotonic() - begun, 1)


def connected():
    return any(n["id"] == ID and n["connected"] for n in value("machines.machine_nodes"))


def becomes(older):
    # An update that goes back also gives config.toml its old words again
    # (agent/src/node/moved.rs). Here only the program changes, so the test does it.
    studio.succeed("systemctl stop agent")
    if older:
        studio.succeed(f"cp -p {CONFIG}.older {CONFIG}; touch /var/lib/older")
    else:
        studio.succeed(f"cp -p {CONFIG} {CONFIG}.older; rm /var/lib/older")
    studio.succeed("systemctl start agent")
    studio.wait_until_succeeds("daedalus-agent status", timeout=60)
    print("NOW", runs())


def both_record():
    for machine in (home, studio):
        record(machine, "eth1")


def read():
    """What of a question could be read, at the home and at the computer."""
    return [on_the_way(m, "eth1", at, QUESTION, ANSWER) for m, at in ((home, "studio:13305"), (studio, f"home:{PORT}"))]


with subtest("0.50.0 is in its home, and its models answer: in the clear, as before"):
    assert runs() == RELEASED, runs()
    studio.succeed("daedalus-agent allow on providers")
    value("machine.policy", {"id": ID, "set": {"providers": {"lemonade": {"port": 13305, "offer": True}}}})
    doc = {
        "schemaVersion": 2,
        "nodes": [{"id": ID, "name": "studio", "os": "linux", "providers": {"lemonade": {"port": 13305}}}],
        "bindings": {"herons": {"machine": ID, "kind": "lemonade", "model": "Meadow-4B-GGUF", "revision": 1}},
    }
    home.succeed(f"cat >/var/lib/test-site/nodes.json <<'END'\n{json.dumps(doc)}\nEND")
    both_record()
    print("BEFORE", answers(), "s")
    assert read() == [[QUESTION, ANSWER]] * 2

with subtest("it is updated: the same home, and nothing can be read any more"):
    both_record()
    becomes(older=False)
    assert runs() != RELEASED, runs()
    print("UPDATED", answers(), "s")
    for _ in range(5):
        assert ANSWER in question()
    # Not even in the first moments, while the home has only its old word of it.
    assert read() == [[], []]

with subtest("the home starts again, and asks nothing in the clear before the line is back"):
    both_record()
    home.succeed("systemctl restart daedalus-controller")
    up()
    print("HOME CAME BACK", answers(), "s")
    assert read() == [[], []]

with subtest("it goes back to 0.50.0: it finds its home, and its models are not asked in the clear"):
    before = studio.succeed("cat /var/lib/model-server/asked")
    both_record()
    becomes(older=True)
    retry(lambda _: connected(), timeout_seconds=90)
    for _ in range(15):
        said = question()
        assert ANSWER not in said, said
        time.sleep(2)
    print("REFUSED", said)
    assert read() == [[], []]
    assert studio.succeed("cat /var/lib/model-server/asked") == before

with subtest("updated again, it answers again"):
    becomes(older=False)
    print("AGAIN", answers(), "s")
