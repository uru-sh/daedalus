//! The list of ../public.rs from its seventh on: what a stranger learns, whose
//! browser they use, how long they stay and what they fill. And what has to pass.

use super::*;
use crate::node::front::places::{FORMS_EACH, KNOCKING};

// 7

#[test]
fn the_page_of_the_refused_names_nothing() {
    let o = open();
    let page = o.send(&from(NAME, "GET /", "Accept: text/html\r\n"));
    let all = format!("{}{}", page.head, page.body).to_lowercase();
    let version = env!("CARGO_PKG_VERSION");
    for word in [
        "photos",
        "daedalus",
        "uru",
        "desk",
        "example.org",
        "server:",
        version,
        &o.key,
    ] {
        assert!(!all.contains(word), "{word}: {all}");
    }
    o.refuses("a program", &o.send(&from(NAME, "GET /", "")));
    // Off or on, the same for whoever has no key.
    o.front.here(vec![App {
        not: Some("It stopped.".into()),
        ..keyed("photos", &o.photos)
    }]);
    o.refuses("off", &o.send(&from(NAME, "GET /", "")));
    let got = o.get("/", "");
    assert_eq!(got.number, 503);
    assert!(got.body.contains("It stopped."));
    assert!(got
        .head
        .contains("Cloudflare-CDN-Cache-Control: no-store\r\n"));
}

#[test]
fn the_key_and_our_cookie_never_reach_the_app() {
    let o = open();
    let cookie = o.cookie();
    let (_doors, port) = listening_in(&o.front, &o.dir);
    let word = cookie.split_once('=').unwrap().1;
    for cookies in [
        format!("Cookie: {cookie}\r\n"),
        format!("Cookie: a=1; {cookie}; b=2\r\n"),
        format!("Cookie: a=1;{cookie};b=2\r\n"),
        format!("Cookie: a=1; b=2\r\nCookie: {cookie}\r\n"),
    ] {
        let more = format!("{cookies}X_Door_Key: {}\r\n", o.key);
        let far = o.get("/echo", &more);
        // A program sends the same to its address at home.
        let home = get(port, "photos", "/echo", &format!("{}{more}", o.with()));
        for got in [far, home] {
            assert_eq!(got.number, 200);
            let heard = got.body.to_lowercase();
            assert!(!heard.contains(&o.key) && !heard.contains(word) && !heard.contains("door"));
            if cookies.contains("a=1") {
                assert!(heard.contains("cookie: a=1; b=2\n"), "{heard}");
            } else {
                assert!(!heard.contains("cookie"), "{heard}");
            }
        }
    }
}

#[test]
fn nothing_is_kept_on_the_way() {
    let o = open();
    let ws = "Connection: Upgrade\r\nUpgrade: websocket\r\n";
    let mut to = knock_as(&o.front, Some(TUNNEL));
    let text = from(NAME, "GET /ws", &format!("{}{ws}", o.with()));
    to.write_all(text.as_bytes()).unwrap();
    to.shutdown(Shutdown::Write).unwrap();
    let all = [
        o.send(&from(NAME, "GET /", "")),
        o.types(&o.key, ""),
        o.get("/", ""),
        o.get("/range", ""),
        o.get("/kept", ""),
        read(to),
    ];
    for got in &all {
        let head = got.head.to_lowercase();
        let said = head.matches("cdn-cache-control: ").count();
        let ours = head
            .matches("\r\ncloudflare-cdn-cache-control: no-store\r\n")
            .count();
        assert_eq!((said, ours), (1, 1), "{head}");
    }
    // An app does not set our cookie, and keeps its own.
    let kept = &all[4].head;
    assert!(!kept.contains("door") && kept.contains("c=3"), "{kept}");
    // At home the app's own word stands.
    let (_doors, port) = listening_in(&o.front, &o.dir);
    assert!(get(port, "photos", "/kept", "")
        .head
        .contains("CDN-Cache-Control: max-age=99"));
}

#[test]
fn a_key_is_in_no_message_and_its_file_is_the_agent_s_own() {
    let o = open();
    let said = format!("{:?}", o.front.now.lock_ok().kept);
    assert!(said.contains(NAME) && !said.contains(&o.key), "{said}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(o.dir.join("front.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
    }
}

// 8

#[test]
fn another_site_uses_nobody_s_cookie() {
    let o = open();
    let cookie = format!("Cookie: {}\r\n", o.cookie());
    let ws = "Connection: Upgrade\r\nUpgrade: websocket\r\n";
    for (first, more) in [
        (
            "POST /",
            "Origin: https://evil.example\r\nContent-Length: 0\r\n".to_string(),
        ),
        ("POST /", "Origin: null\r\nContent-Length: 0\r\n".into()),
        (
            "POST /",
            format!("Origin: http://{NAME}\r\nContent-Length: 0\r\n"),
        ),
        // Another name under the same domain: the same site, for a browser.
        (
            "POST /",
            "Origin: https://notes.example.org\r\nSec-Fetch-Site: same-site\r\n".into(),
        ),
        (
            "GET /ws",
            format!("Origin: https://notes.example.org\r\n{ws}"),
        ),
        ("GET /ws", format!("Origin: https://evil.example\r\n{ws}")),
        (
            "GET /",
            "Sec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: no-cors\r\nSec-Fetch-Dest: image\r\n"
                .into(),
        ),
        (
            "GET /",
            "Sec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: iframe\r\n"
                .into(),
        ),
    ] {
        let got = o.send(&from(NAME, first, &format!("{cookie}{more}")));
        o.refuses(&more, &got);
    }
    // A link to it, and its own pages.
    let link =
        "Sec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\n";
    let own =
        format!("Origin: https://{NAME}\r\nSec-Fetch-Site: same-origin\r\nContent-Length: 0\r\n");
    for (first, more) in [("GET /", link), ("POST /", &own)] {
        o.takes(
            more,
            &o.send(&from(NAME, first, &format!("{cookie}{more}"))),
        );
    }
}

#[test]
fn our_page_leads_to_this_app_alone() {
    let o = open();
    for from in [
        "https://evil.example/x",
        "https://photos.example.org@evil.example/",
        "//evil.example",
    ] {
        let got = o.types(&o.key, &format!("Referer: {from}\r\n"));
        assert!(
            got.head.contains(&format!("Location: https://{NAME}/\r\n")),
            "{got:?}"
        );
    }
}

// 9

/// A stream and a WebSocket that go on until somebody ends them.
pub(super) fn going_on(o: &Open) -> [BufReader<TcpStream>; 2] {
    ["/events", "/ws"].map(|path| {
        let more = match path {
            "/ws" => format!("{}Connection: Upgrade\r\nUpgrade: websocket\r\n", o.with()),
            _ => o.with(),
        };
        let mut to = knock_as(&o.front, Some(TUNNEL));
        to.write_all(from(NAME, &format!("GET {path}"), &more).as_bytes())
            .unwrap();
        to.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut from = BufReader::new(to);
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert!(from.read_line(&mut head).unwrap() > 0, "{head}");
        }
        assert!(head.starts_with("HTTP/1.1 200 ") || head.starts_with("HTTP/1.1 101 "));
        o.photos.asked.recv().unwrap();
        from
    })
}

#[track_caller]
pub(super) fn ends(visits: [BufReader<TcpStream>; 2]) {
    let at = Instant::now();
    for mut visit in visits {
        let mut rest = [0; 4096];
        // A stream that goes on would be read without end.
        while matches!(visit.read(&mut rest), Ok(1..)) {
            assert!(at.elapsed() < Duration::from_secs(2), "it goes on");
        }
    }
    assert!(at.elapsed() < Duration::from_secs(2), "{:?}", at.elapsed());
}

#[test]
fn closed_is_closed_at_once() {
    let o = open();
    let cookie = format!("Cookie: {}\r\n", o.cookie());
    let visits = going_on(&o);
    o.front.close_address("photos").unwrap();
    ends(visits);
    o.photos.gone.recv_timeout(Duration::from_secs(5)).unwrap();
    o.refuses("the key", &o.get("/", ""));
    o.refuses("the cookie", &o.send(&from(NAME, "GET /", &cookie)));
    o.refuses("typed", &o.types(&o.key, ""));
    assert!(o.front.now.lock_ok().guests.is_empty());
    // Opened again: with the same key.
    assert_eq!(o.front.open_address("photos").unwrap(), o.key);
    o.takes("opened again", &o.get("/", ""));
}

/// Between the yes and the app's first byte.
#[test]
fn closed_while_the_app_is_reached_asks_it_nothing() {
    let photos = app("photos");
    let own = Arc::<OnceLock<Arc<Front>>>::default();
    let closes = own.clone();
    let mut f = Front::new(Ways {
        caller: Box::new(|_, _| None),
        allowed: Box::new(Allowed::default),
        tunnel: Box::new(|| Allowed {
            peers: vec![TUNNEL],
        }),
        app: Box::new(move |at| {
            let _ = closes.get().unwrap().close_address("photos");
            to_app(at)
        }),
        away: Box::new(|a| Err(Why::NoHome(a.name.clone()))),
        computer: "desk".into(),
    });
    let file = std::env::temp_dir().join(format!("daedalus-race-{}.json", std::process::id()));
    f.file = OnceLock::from(file.clone());
    f.here(vec![keyed("photos", &photos)]);
    let f = Arc::new(f);
    assert!(own.set(f.clone()).is_ok());
    let key = f.open_address("photos").unwrap();
    let mut to = knock_as(&f, Some(TUNNEL));
    let text = from(
        NAME,
        "POST /",
        &format!("X-Door-Key: {key}\r\nContent-Length: 0\r\n"),
    );
    to.write_all(text.as_bytes()).unwrap();
    let mut said = Vec::new();
    let _ = to.read_to_end(&mut said);
    assert!(said.is_empty());
    let asked = photos.asked.recv_timeout(Duration::from_millis(300));
    assert!(asked.is_err(), "{asked:?}");
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_new_key_ends_the_old_one_and_all_it_opened() {
    let mut o = open();
    let cookie = format!("Cookie: {}\r\n", o.cookie());
    let visits = going_on(&o);
    let key = o.front.new_key("photos").unwrap();
    ends(visits);
    o.refuses("the old key", &o.get("/", ""));
    o.refuses("the old cookie", &o.send(&from(NAME, "GET /", &cookie)));
    assert_eq!(o.front.key("photos").as_ref(), Some(&key));
    o.key = key;
    o.takes("the new key", &o.get("/", ""));
    // A closed one gets a new key and stays closed.
    o.front.close_address("photos").unwrap();
    o.key = o.front.new_key("photos").unwrap();
    o.refuses("closed", &o.get("/", ""));
}

#[test]
fn a_restart_changes_nothing() {
    let o = open();
    let again = |o: &Open| {
        let f = front(
            Some(ME),
            vec![keyed("photos", &o.photos), keyed("notes", &o.notes)],
        );
        f.open(o.dir.join("front.json"));
        f
    };
    let f = again(&o);
    assert_eq!(f.key("photos").as_ref(), Some(&o.key));
    o.takes("open", &send(&f, &from(NAME, "GET /", &o.with())));
    o.front.close_address("photos").unwrap();
    o.refuses("closed", &send(&again(&o), &from(NAME, "GET /", &o.with())));
}

#[test]
fn what_cannot_be_kept_is_not_opened_and_is_closed_all_the_same() {
    let photos = app("photos");
    let f = front(Some(ME), vec![keyed("photos", &photos)]);
    assert!(f.open_address("photos").is_err());
    assert!(f.key("photos").is_none());

    let o = open();
    // Its file can no longer be written.
    let mut now = o.front.now.lock_ok();
    let kept = std::mem::take(&mut now.kept);
    drop(now);
    let f = front(Some(ME), vec![keyed("photos", &o.photos)]);
    f.now.lock_ok().kept = kept;
    let text = from(NAME, "GET /", &o.with());
    o.takes("open", &send(&f, &text));
    assert!(f.new_key("photos").is_err());
    assert!(f.close_address("photos").is_err());
    o.refuses("closed", &send(&f, &text));
}

// 10

/// Until so many are there.
#[track_caller]
pub(super) fn wait(what: &str, n: usize, are: impl Fn() -> usize) {
    let at = Instant::now();
    while are() != n {
        assert!(
            at.elapsed() < Duration::from_secs(8),
            "{what}: {}, not {n}",
            are()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn strangers_take_no_place_of_the_home_s_nor_of_whoever_has_the_key() {
    let o = open();
    let (_doors, port) = listening_in(&o.front, &o.dir);
    let places = &o.front.places;
    let knocking = |n| wait("knocking", n, || places.knocking.load(Ordering::Acquire));
    let forms = |n| wait("forms", n, || places.forms.lock_ok().values().sum());
    // Forms that never come.
    let form = from(NAME, "POST /.door", "Content-Length: 900\r\n");
    let slow: Vec<_> = (0..FORMS_EACH)
        .map(|_| {
            let mut to = knock_as(&o.front, Some(TUNNEL));
            to.write_all(form.as_bytes()).unwrap();
            to
        })
        .collect();
    forms(FORMS_EACH);
    o.refuses("one form more", &o.types(&o.key, ""));
    o.takes("with the key", &o.get("/", ""));
    // Whoever says nothing.
    let silent: Vec<_> = (0..KNOCKING)
        .map(|_| knock_as(&o.front, Some(TUNNEL)))
        .collect();
    knocking(KNOCKING);
    let more = read(knock_as(&o.front, Some(TUNNEL)));
    assert_eq!((more.number, more.body.contains(CLOSED)), (403, true));
    // The home's own visits do not notice.
    assert_eq!(o.front.open.load(Ordering::Acquire), 0);
    assert_eq!(get(port, "photos", "/", "").body, "photos");
    o.photos.asked.recv().unwrap();
    drop((slow, silent));
    knocking(0);
    forms(0);
    o.takes("after them", &o.get("/", ""));
}

#[test]
fn whoever_was_let_in_takes_no_stranger_s_place() {
    let o = open();
    let visits = going_on(&o);
    let places = &o.front.places;
    assert_eq!(places.knocking.load(Ordering::Acquire), 0);
    assert_eq!(o.front.now.lock_ok().guests.len(), 2);
    assert_eq!(o.front.open.load(Ordering::Acquire), 0);
    drop(visits);
}

#[test]
fn a_form_has_an_end() {
    let o = open();
    let long = format!("a={}&key={}", "x".repeat(2000), o.key);
    let post = format!("Content-Length: {}\r\n", long.len());
    let got = o.send(&(from(NAME, "POST /.door", &post) + &long));
    o.refuses("too long", &got);
    let parts = from(NAME, "POST /.door", "Transfer-Encoding: chunked\r\n");
    let endless = parts + "40\r\n" + &"x".repeat(64) + "\r\n";
    let more = format!("40\r\n{}\r\n", "x".repeat(64)).repeat(30);
    o.refuses("without end", &o.send(&(endless + &more)));
}

#[test]
fn a_refused_one_who_goes_on_sending_is_let_go() {
    let o = open();
    let mut to = knock_as(&o.front, Some(TUNNEL));
    let head = from(
        NAME,
        "POST /upload",
        &format!("Content-Length: {}\r\n", 1u64 << 40),
    );
    to.write_all(head.as_bytes()).unwrap();
    to.set_write_timeout(Some(Duration::from_secs(10))).unwrap();
    let (part, at) = (vec![7; 1 << 16], Instant::now());
    while to.write_all(&part).is_ok() {
        assert!(at.elapsed() < Duration::from_secs(8), "still read");
    }
    assert!(o.photos.asked.try_recv().is_err());
}

// What has to pass.

#[test]
fn a_large_upload_and_a_stream_pass() {
    let o = open();
    const SIZE: usize = 256 << 20;
    let mut to = knock_as(&o.front, Some(TUNNEL));
    let more = format!("{}Content-Length: {SIZE}\r\n", o.with());
    to.write_all(from(NAME, "POST /upload", &more).as_bytes())
        .unwrap();
    let part = vec![7; 1 << 20];
    for _ in 0..SIZE >> 20 {
        to.write_all(&part).unwrap();
    }
    assert_eq!(read(to).body, SIZE.to_string());
    o.photos.asked.recv().unwrap();

    let [mut events, mut ws] = going_on(&o);
    let mut line = String::new();
    events.read_line(&mut line).unwrap();
    assert_eq!(line, "data: 0\n");
    ws.get_mut().write_all(b"hello").unwrap();
    let mut said = [0; 5];
    ws.read_exact(&mut said).unwrap();
    assert_eq!(&said, b"hello");
    // Who leaves ends it in the app too.
    drop(events);
    o.photos.gone.recv_timeout(Duration::from_secs(5)).unwrap();
}

#[test]
fn bytes_of_a_part_of_a_file_pass() {
    let o = open();
    let got = o.get("/range", "Range: bytes=2-4\r\n");
    assert_eq!((got.number, &*got.body), (206, "bytes=2-4!"));
}
