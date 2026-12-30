use std::net::IpAddr;

use super::*;

fn files() -> Files {
    Files {
        dir: "/data/a b/way-in".into(),
        door: "/data/a b/run/tunnel.sock".into(),
    }
}

/// The wall is only as good as this list: single addresses of Cloudflare's, on
/// its own networks, and the name servers.
#[test]
fn it_gets_out_to_cloudflare_and_nowhere_else() {
    let text = unit(&files(), Path::new("/opt/x/agent"));
    let of = |word: &str| -> Vec<String> {
        let lines = text.lines().filter_map(|l| l.strip_prefix(word));
        lines.map(String::from).collect()
    };
    assert_eq!(of("IPAddressDeny="), ["any"]);
    let open = of("IPAddressAllow=");
    assert_eq!(open.len(), 43);
    for ip in &open {
        // No range, and no word such as "localhost".
        assert!(ip.parse::<IpAddr>().is_ok(), "{ip}");
        let known = [
            "198.41.192.",
            "198.41.200.",
            "2606:4700:a0::",
            "2606:4700:a8::",
        ];
        let names = ["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111"];
        assert!(
            known.iter().any(|k| ip.starts_with(k)) || names.contains(&ip.as_str()),
            "{ip}"
        );
    }
    // Whom it asks for names is open, and nobody else is asked.
    for line in resolv_conf().lines() {
        let ip = line.strip_prefix("nameserver ").unwrap();
        assert!(open.iter().any(|o| o == ip), "{ip}");
    }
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
