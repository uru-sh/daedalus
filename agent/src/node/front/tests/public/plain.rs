//! Whoever came to Cloudflare over plain http: sent to https, and nothing else.

use super::super::super::decide::{decide, From, Named, No};
use super::super::super::public::{HSTS, IN_CLEAR};
use super::*;

/// What Cloudflare says of a visit that did not come over https, or what is
/// not said by it.
const PLAIN: [&str; 7] = [
    "X-Forwarded-Proto: http\r\nCF-Visitor: {\"scheme\":\"http\"}\r\n",
    "X-Forwarded-Proto: https\r\nCF-Visitor: {\"scheme\":\"http\"}\r\n",
    "X-Forwarded-Proto: http\r\nCF-Visitor: {\"scheme\":\"https\"}\r\n",
    "X-Forwarded-Proto: http\r\nX-Forwarded-Proto: https\r\n",
    "X-Forwarded-Proto: https, http\r\n",
    "X-Forwarded-Proto: https\r\nCF-Visitor: https\r\n",
    "",
];

fn plain(said: &str, name: &str, first: &str, more: &str) -> String {
    from(name, first, more).replace(HTTPS, said)
}

#[track_caller]
fn forwarded(got: &Got, to: &str) {
    assert_eq!((got.number, &*got.body), (301, ""), "{got:?}");
    assert!(
        got.head.contains(&format!("\r\nLocation: {to}\r\n")),
        "{got:?}"
    );
    let head = got.head.to_lowercase();
    assert!(
        !head.contains("set-cookie") && !head.contains("strict-transport"),
        "{head}"
    );
}

#[test]
fn a_plain_visit_is_sent_to_https_whatever_it_brings() {
    let o = open();
    let cookie = format!("Cookie: {}\r\n", o.cookie());
    for said in PLAIN {
        for more in [String::new(), o.with(), cookie.clone()] {
            let got = o.send(&plain(said, NAME, "GET /album?a=1", &more));
            forwarded(&got, &format!("https://{NAME}/album?a=1"));
        }
        let ws = format!("{}Connection: Upgrade\r\nUpgrade: websocket\r\n", o.with());
        let got = o.send(&plain(said, NAME, "GET /ws", &ws));
        forwarded(&got, &format!("https://{NAME}/ws"));
        // A key that was typed is not passed on, nor taken.
        let form = format!("key={}", o.key);
        let size = format!("Content-Length: {}\r\n", form.len());
        let got = o.send(&(plain(said, NAME, "POST /.door", &size) + &form));
        forwarded(&got, &format!("https://{NAME}/"));
        // Every name alike.
        for name in ["notes.example.org", "nobody.example.org"] {
            let got = o.send(&plain(said, name, "GET /", ""));
            forwarded(&got, &format!("https://{name}/"));
        }
    }
    let asked = o.photos.asked.recv_timeout(Duration::from_millis(50));
    assert!(asked.is_err(), "{asked:?}");
}

#[test]
fn a_forward_leads_to_a_name_or_nowhere() {
    let o = open();
    for name in [
        "",
        "evil.example/x",
        "a@evil.example",
        "photos.example.org:80",
        "a\tb",
    ] {
        let mut to = knock_as(&o.front, Some(TUNNEL));
        to.write_all(plain(PLAIN[0], name, "GET /", "").as_bytes())
            .unwrap();
        let mut said = String::new();
        to.read_to_string(&mut said).unwrap();
        assert!(said.is_empty(), "{name}: {said}");
    }
}

/// The one place that says yes says no to it too.
#[test]
fn neither_key_nor_cookie_counts_in_a_plain_visit() {
    let o = open();
    let cookie = format!("Cookie: {}\r\n", o.cookie());
    let (visitor, _there) = pair();
    let mut visitor = http::Reader::new(Sock::Tcp(visitor));
    for (said, yes) in [(HTTPS, true), (PLAIN[0], false), ("", false)] {
        for more in [o.with(), cookie.clone()] {
            let (mut to, there) = pair();
            visitor.sock = Sock::Tcp(there);
            to.write_all(plain(said, NAME, "GET /", &more).as_bytes())
                .unwrap();
            let head = visitor.head(None).unwrap().unwrap();
            let (app, address) = o.front.asked(&head).unwrap();
            let from = From::Tunnel {
                caller: Some(&TUNNEL),
                allowed: &Allowed {
                    peers: vec![TUNNEL],
                },
                address: &address,
                typed: None,
            };
            let said = decide(&from, app.who, false, &head, Named::Public { name: NAME });
            assert_eq!(said, if yes { Ok(()) } else { Err(No::Stranger) });
        }
    }
}

#[test]
fn a_browser_that_was_here_keeps_to_https_for_this_name_alone() {
    let o = open();
    assert!(HSTS.starts_with("max-age=31536000") && !HSTS.to_lowercase().contains("sub"));
    let off = App {
        not: Some("It stopped.".into()),
        ..keyed("photos", &o.photos)
    };
    let mut all = vec![
        o.send(&from(NAME, "GET /", "")),
        o.types(&o.key, ""),
        o.get("/", ""),
        // This one says it for every name below its own.
        o.get("/kept", ""),
    ];
    // At home there is no https to keep to.
    let (_doors, port) = listening_in(&o.front, &o.dir);
    let home = get(port, "photos", "/", "");
    assert!(!home.head.to_lowercase().contains("strict-transport"));
    o.front.here(vec![off]);
    all.push(o.get("/", ""));
    assert_eq!(
        all.iter().map(|g| g.number).collect::<Vec<_>>(),
        [403, 303, 200, 200, 503]
    );
    for got in all {
        let head = got.head.to_lowercase();
        assert_eq!(
            head.matches("strict-transport-security: ").count(),
            1,
            "{head}"
        );
        assert!(
            head.contains(&format!("strict-transport-security: {HSTS}\r\n")),
            "{head}"
        );
    }
}

#[test]
fn the_page_and_the_shown_address_go_to_https() {
    let o = open();
    // What could not be read may have come over plain http.
    let got = o.send("GET / HTTP/9\r\n\r\n");
    assert_eq!(got.number, 403);
    assert!(
        got.head.contains("; upgrade-insecure-requests\r\n"),
        "{got:?}"
    );
    let address = o.front.address("photos").unwrap();
    assert_eq!(address, format!("https://{NAME}"));
    assert_eq!(o.front.address("notes"), None);
    assert!(IN_CLEAR.contains("https://"));
}
