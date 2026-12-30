use super::*;

fn files() -> Files {
    Files {
        dir: "/data/a b/way-in".into(),
        door: "/data/a b/run/tunnel.sock".into(),
    }
}

/// Every address this computer or a home can have: the wall is only as good
/// as this list.
#[test]
fn the_home_is_closed_and_nothing_is_let_through_again() {
    let text = unit(
        &files(),
        Path::new("/opt/x/agent"),
        &["203.0.113.0/24".into()],
    );
    for net in [
        "127.0.0.0/8",
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "169.254.0.0/16",
        "100.64.0.0/10",
        "0.0.0.0/8",
        "224.0.0.0/4",
        "240.0.0.0/4",
        "::/127",
        "fc00::/7",
        "fe80::/10",
        "ff00::/8",
        "::ffff:0:0/96",
        "64:ff9b::/96",
        "2002::/16",
        "203.0.113.0/24",
    ] {
        assert!(text.contains(&format!("\nIPAddressDeny={net}\n")), "{net}");
    }
    assert!(
        !text.contains("IPAddressAllow"),
        "it would open every port of it"
    );
    // Names are asked of an address that is open.
    for ip in NAMES.lines().filter_map(|l| l.strip_prefix("nameserver ")) {
        if let Ok(ip) = ip.parse::<Ipv4Addr>() {
            assert!(!at_home(ip), "{ip}");
        }
    }
}

#[test]
fn the_unit_looks_at_the_wall_first_and_has_no_rights() {
    let text = unit(&files(), Path::new("/opt/x/agent"), &[]);
    let before = text.find("\nExecStartPre=/agent way-in-wall\n").unwrap();
    assert!(before < text.find("\nExecStart=/way-in tunnel ").unwrap());
    for line in [
        "User=uru-tunnel",
        "NoNewPrivileges=yes",
        "CapabilityBoundingSet=",
        "TemporaryFileSystem=/:ro",
        "Restart=no",
        "StandardError=append:/data/a b/way-in/log",
    ] {
        assert!(text.contains(&format!("\n{line}\n")), "{line}");
    }
    // Of the home's folder: its own files and the front's socket.
    let bound: Vec<&str> = text.lines().filter(|l| l.contains("/data/")).collect();
    assert_eq!(bound.len(), 5, "{bound:#?}");
    assert!(bound
        .iter()
        .all(|l| l.contains("/way-in/") || l.contains("/tunnel.sock")));
    assert!(bound.contains(&"BindReadOnlyPaths=\"/data/a b/way-in/key\":/key"));
    // Its command names the key as a file.
    let start = text.lines().find(|l| l.starts_with("ExecStart=")).unwrap();
    assert!(start.ends_with(" run --token-file /key"), "{start}");
}

#[test]
fn the_networks_it_is_on_are_closed_too() {
    let inet6 = "20010db800010002021122fffe334455 02 40 00 00 eth0\n\
                 fe80000000000000021122fffe334455 02 40 20 80 eth0\n\
                 00000000000000000000000000000001 01 80 10 80 lo\n";
    // The last is a way out with no gateway (ppp): it is the internet, and
    // stays open.
    let route = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n\
                 eth0\t00000000\t017100CB\t0003\t0\t0\t0\t00000000\n\
                 eth0\t007100CB\t00000000\t0001\t0\t0\t0\t00FFFFFF\n\
                 eth1\t0000A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\n\
                 ppp0\t00000000\t00000000\t0001\t0\t0\t0\t00000000\n";
    let trie = "Main:\n  +-- 0.0.0.0/0 3 0 5\n\
                |-- 203.0.113.7\n/32 host LOCAL\n\
                |-- 203.0.113.255\n/32 link BROADCAST\n\
                |-- 127.0.0.1\n/32 host LOCAL\n";
    assert_eq!(
        networks_in(inet6, route, trie),
        ["2001:db8:1::/48", "203.0.113.0/24", "203.0.113.7/32"]
    );
}

#[test]
fn an_account_of_somebody_else_is_not_used() {
    let line = |home: &str| format!("root:x:0:0::/root:/bin/sh\n{USER}:x:990:991::{home}:/no\n");
    assert_eq!(account_in("root:x:0:0::/root:/bin/sh\n"), Ok(None));
    assert_eq!(account_in(&line(PLACE)), Ok(Some((990, 991))));
    assert!(account_in(&line("/home/x")).is_err());
}

/// Not "it did not answer": only the system's own no is a wall.
#[test]
fn only_a_refusal_by_the_system_is_a_wall() {
    use std::io::Error;
    let home = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let lan: IpAddr = "192.168.1.2".parse().unwrap();
    let no = || Err(Error::from(ErrorKind::PermissionDenied));
    let none = || Err(Error::from(ErrorKind::AddrNotAvailable));
    assert!(closed(&[(home, no()), (lan, no())]));
    assert!(closed(&[(home, no()), (lan, none())]));
    assert!(!closed(&[(home, Ok(())), (lan, no())]));
    assert!(!closed(&[(home, no()), (lan, Ok(()))]));
    assert!(!closed(&[(home, Err(ErrorKind::ConnectionRefused.into()))]));
    assert!(!closed(&[(lan, no())]));
    assert!(!closed(&[]));
}

/// This test runs with no wall around it, and the look says so.
#[test]
fn the_look_finds_that_there_is_no_wall() {
    assert!(look_at_wall().is_err());
}
