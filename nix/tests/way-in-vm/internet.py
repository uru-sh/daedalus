# The internet: what the agent lets it reach, and the rest, where the addresses are
# too that Cloudflare's VPN gives to people's computers.
LISTED = ["198.41.192.7:7844", "[2606:4700:a0::1]:7844", "104.18.0.109:443"]
OTHERS = ["198.41.127.1:7844", "172.64.128.1:443", "[2606:4700:cf1:1000::1]:7844",
          "203.0.113.5:80", "[2001:db8:5::5]:80"]


def internet(m, account=""):
    """A home beside the computer, and an internet with Cloudflare: as far as the
    tunnel asks for it, or with an account and its pages (pretend.go). A power cut
    takes them along."""
    m.succeed(
        "ip netns add out",
        "ip link add home type veth peer name eth0 netns out",
        "ip addr add 10.9.0.1/24 dev home && ip addr add fd00:9::1/64 dev home nodad && ip link set home up",
        "ip -n out addr add 10.9.0.2/24 dev eth0 && ip -n out addr add fd00:9::2/64 dev eth0 nodad",
        "ip -n out link set eth0 up && ip -n out link set lo up && ip -n out addr add 1.1.1.1/32 dev lo",
        "ip route add 1.1.1.1/32 via 10.9.0.2",
        *[
            line
            for to in LISTED + OTHERS
            for ip in [to.rsplit(":", 1)[0].strip("[]")]
            for line in [
                f"ip -n out addr add {ip} dev lo" + (" nodad" if ":" in ip else ""),
                f"ip route add {ip} via " + ("fd00:9::2" if ":" in ip else "10.9.0.2"),
            ]
        ],
        f"systemd-run --unit=test-outside --collect ip netns exec out {PRETEND} outside {account}",
    )
