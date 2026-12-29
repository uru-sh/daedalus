# A phone opens an app at home from another network (card 18.3). The home has no
# domain, no tunnel and no way in from outside; once the phone's Wi-Fi is off, only
# the meeting server is on both networks, and it passes nothing on but its relay.
APP = "http://metube.localhost/"
# What the phone says to the app, and what the app shows.
SAID, SHOWN = "forty-two herons", "<title>MeTube</title>"

start_all()
net.wait_for_unit("images-are-here.service")
net.wait_for_open_port(443)
other.wait_for_unit("agent.service")


def nothing_read(machine, card):
    assert on_the_way(machine, card, f"{ip_of(net, card)}:5000", SAID, SHOWN) == []


def way():
    other.succeed("echo status >>/tmp/to-phone; sleep 0.5")
    link = json.loads(other.succeed("tail -n 1 /tmp/phone"))
    print("LINK", json.dumps({k: link[k] for k in ("state", "connected", "way", "line", "error")}))
    return link["way"] if link["connected"] and link["line"] else None


def opens(its):
    """The app through the phone, waited for as somebody would."""
    begun = time.monotonic()
    words = ("--retry", "25", "--retry-delay", "1", "--retry-max-time", "60", "--retry-all-errors")
    try:
        page = by_phone(its["apps"], APP, "-H", f"X-Said: {SAID}", *words)
    except Exception:
        way()
        print("HOME SAYS", desk.succeed(f"tail -n 60 /var/lib/{AGENT}/logs/agent.log*"))
        raise
    assert SHOWN in page, page[:600]
    return round(time.monotonic() - begun, 1)


with subtest("a home, an app, and a phone that joins at home"):
    fresh()
    browse("owner", start_here(), "Ana")
    browse("pick", "metube")
    browse("open", "metube", within=300)
    # The one thing its owner has to ask for: the relay serves the homes on its list.
    key = desk.wait_until_succeeds(f"grep -ohE \"this home's key.*\" /var/lib/{AGENT}/logs/agent.log* | grep -oE '[0-9a-f]{{64}}' | tail -1").strip()
    net.succeed(f"sed 's/\"homes\":\\[\\]/\"homes\":[\"{key}\"]/' /etc/meet.json >/run/meet.json; grep -q {key} /run/meet.json; systemctl restart meet")
    net.wait_for_open_port(443)
    record(desk, "eth1")
    record(other, "eth1", "eth2")
    record(net, "eth1", "eth2")
    its = phone()
    print("AT HOME", opens(its), "s")
    retry(lambda _: way() == "direct", timeout_seconds=30)

with subtest("its Wi-Fi goes: another network, and no way to the home but the relay"):
    address = ip_of(desk)
    nothing_read(other, "eth1")
    other.succeed(f"ip link set eth1 down; ip route replace {ip_of(net)}/32 dev eth2")
    other.fail(f"ping -c 1 -W 2 {address}")
    other.fail(f"curl -sSk -m 5 https://{address}:7788/")
    for machine in (desk, other):
        machine.fail("ip -o link | grep -iE 'wireguard|wg[0-9]|tun[0-9]'")
        machine.fail("ip -d link show type wireguard | grep .")
    print("AWAY", opens(its), "s")
    retry(lambda _: way() == "relay", timeout_seconds=30)

with subtest("the app of the phone is ended and started there, away from home"):
    other.succeed("echo again >>/tmp/to-phone")
    other.wait_until_succeeds("tail -n 1 /tmp/phone | grep -q '\"apps\"'", timeout=60)
    its = json.loads(other.succeed("tail -n 1 /tmp/phone"))
    print("STARTED AWAY", opens(its), "s")
    # The home's own page too: there the app is chosen.
    said = json.loads(by_phone(its["pages"], its["app"] + "/operations/bootstrap", "-H", f"Authorization: Bearer {its['token']}"))
    assert said["signedIn"] is True and said["ownHome"] is True, said
    assert way() == "relay"

with subtest("nothing it said, and nothing the app showed, could be read on any network"):
    for machine, card in ((other, "eth2"), (net, "eth2"), (net, "eth1"), (desk, "eth1")):
        nothing_read(machine, card)

with subtest("the home restarts, and the phone finds it again"):
    desk.succeed("systemctl restart agent")
    print("HOME CAME BACK", opens(its), "s")

with subtest("home again: the straight way, with nothing to press"):
    other.succeed(f"ip route del {ip_of(net)}/32 dev eth2; ip link set eth1 up")
    retry(lambda _: way() == "direct", timeout_seconds=60)
    print("HOME", opens(its), "s")
