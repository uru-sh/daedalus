# What anybody on a network could read: every packet of a network card, recorded.
import shlex


def record(machine, *cards):
    """Every packet of these network cards, until `on_the_way`."""
    for card in cards:
        machine.succeed(
            f"systemd-run --unit=record-{card} --collect --setenv=PATH=/run/current-system/sw/bin "
            f"tcpdump -Z root -i {card} -s 0 -U -w /tmp/{card}.pcap"
        )
        machine.wait_until_succeeds(f"test -s /tmp/{card}.pcap", timeout=20)


def on_the_way(machine, card, plain, *words):
    """Which of these words could be read there. `plain` is whom this computer asks in
    the clear on purpose. That is found, so the recording sees what there is to see."""
    machine.succeed(f"curl -sS -m 10 -o /dev/null --interface {card} http://{plain}/said-in-the-clear || true")
    machine.succeed(f"sleep 1; systemctl stop record-{card}")
    said = [w for w in ("said-in-the-clear", *words) if machine.execute(f"grep -aqF {shlex.quote(w)} /tmp/{card}.pcap")[0] == 0]
    print("RECORDED", machine.name, card, machine.succeed(f"stat -c %s /tmp/{card}.pcap").strip(), "bytes, to read in it:", said)
    assert said and said[0] == "said-in-the-clear", said
    return said[1:]
