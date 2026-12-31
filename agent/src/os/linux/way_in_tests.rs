use std::net::IpAddr;

use super::*;

fn files() -> Files {
    Files {
        dir: "/data/a b/way-in".into(),
        door: "/data/a b/run/tunnel.sock".into(),
    }
}

/// The bits of a range, or of one address.
fn bits(range: &str) -> (bool, String) {
    let (ip, long) = range.split_once('/').unwrap_or((range, "128"));
    let all = match ip.parse().unwrap() {
        IpAddr::V4(ip) => format!("{:032b}", ip.to_bits()),
        IpAddr::V6(ip) => format!("{:0128b}", ip.to_bits()),
    };
    let long = all.len().min(long.parse().unwrap());
    assert!(!all[long..].contains('1'), "{range} begins elsewhere");
    (ip.contains(':'), all[..long].into())
}

fn holds(range: &str, other: &str) -> bool {
    let ((six, range), (other_six, other)) = (bits(range), bits(other));
    six == other_six && other.starts_with(&range)
}

/// What nobody may add: a home's addresses, this computer's, and those that
/// Cloudflare's VPN gives to people's computers (`CLOUDFLARE`).
#[test]
fn no_address_of_a_person_is_open() {
    let people = [
        "0.0.0.0/8",
        "10.0.0.0/8",
        "100.64.0.0/10",
        "127.0.0.0/8",
        "169.254.0.0/16",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "224.0.0.0/3",
        "::1",
        "::ffff:0:0/96",
        "64:ff9b::/96",
        "fc00::/7",
        "fe80::/10",
        "ff00::/8",
        // The VPN's: names of a private network, the computers, one's own line.
        "172.64.128.0/20",
        "2606:4700:cf1::/48",
        "2606:4700:110::/48",
    ];
    for open in CLOUDFLARE.iter().chain(NAMES) {
        for of in people {
            assert!(!holds(open, of) && !holds(of, open), "{open} and {of}");
        }
    }
}

/// Each address that Cloudflare names for tunnels, by IPv4 and by IPv6, and
/// `api.cftunnel.com` as it was on 2026-12-30.
/// https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/configure-tunnels/tunnel-with-firewall/
#[test]
fn what_the_program_needs_is_open() {
    let mut needed: Vec<String> = [
        "104.18.0.109",
        "104.18.1.109",
        "2606:4700::6812:6d",
        "2606:4700::6812:16d",
    ]
    .map(String::from)
    .to_vec();
    for (net, last) in [
        ("198.41.192.", [7, 27, 37, 47, 57, 67, 77, 107, 167, 227]),
        ("198.41.200.", [13, 23, 33, 43, 53, 63, 73, 113, 193, 233]),
    ] {
        needed.extend(last.map(|n| format!("{net}{n}")));
    }
    for net in ["2606:4700:a0::", "2606:4700:a8::"] {
        needed.extend([1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map(|n| format!("{net}{n}")));
    }
    assert_eq!(needed.len(), 44);
    for ip in needed {
        assert!(CLOUDFLARE.iter().any(|open| holds(open, &ip)), "{ip}");
    }
    // Whom it asks for names is open, and nobody else is asked.
    let asked = resolv_conf().replace("nameserver ", "");
    assert_eq!(asked.lines().collect::<Vec<_>>(), NAMES);
}

/// The whole of it against a copy written down by hand: a line that is changed
/// or gone is a hole, and must be changed here too, on purpose.
#[test]
fn the_unit_is_the_one_that_was_written_down() {
    let text = unit(&files(), Path::new("/opt/x/agent"));
    assert_eq!(text, include_str!("way_in_unit.txt"));
}

#[test]
fn its_key_and_the_front_are_for_its_account_alone() {
    let f = files();
    assert_eq!(its_own(&f), [(f.key(), 0o400), (f.door.clone(), 0o600)]);
}

#[test]
fn an_account_of_somebody_else_is_not_used() {
    let line = |home: &str| format!("root:x:0:0::/root:/bin/sh\n{USER}:x:990:991::{home}:/no\n");
    assert_eq!(account_in("root:x:0:0::/root:/bin/sh\n"), Ok(None));
    assert_eq!(account_in(&line(PLACE)), Ok(Some((990, 991))));
    assert!(account_in(&line("/home/x")).is_err());
}

#[test]
fn a_nixos_has_its_own_tunnel() {
    assert!(can_on(Path::new("/proc/self")).is_err());
    assert!(can_on(Path::new("/nothing/here")).is_ok());
}
