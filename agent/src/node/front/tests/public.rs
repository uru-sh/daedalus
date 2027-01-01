//! Whoever knocks from the internet (../public.rs). What they may try, written
//! before the code, each with its test below, from 7 on in public/stays.rs, and
//! with more of 9 and 10 in public/ends.rs and public/fills.rs:
//!
//! 1. **Come in by another way**: over the socket from another account of this
//!    computer, as root, or as nobody the system can name; or by a name of the
//!    internet at the door of this computer or of the home network.
//! 2. **Ask for another name**: none, two, with a port or a dot behind it, of a
//!    domain that only ends the same; the home's pages, its models, an app of
//!    another computer, one that the plan opens and the owner did not, one that
//!    the owner opened under an older name, one that is not `keyed`.
//! 3. **Come without the key**: none, a part of it, two, another app's; a cookie
//!    of another app, one that is over or altered, one of an older key.
//! 4. **Reach our own pages by a path**: `/.door` in other words, the pages of
//!    the home below an app's name.
//! 5. **Hide a request**: two lengths, a length and parts, a bare line feed, a
//!    folded line, HTTP/2 and its names, a whole address, CONNECT, HTTP/2 inside
//!    an upgrade, a second request behind the first.
//! 6. **Say who they are**: as somebody at home, on this computer, or twice; and
//!    tell the app so with every header that programs believe.
//! 7. **Learn something**: which names exist, what runs here, what was wrong with
//!    the key; the key itself from the app, the log or a page that was kept on
//!    the way.
//! 8. **Use somebody's browser**: a page, form or WebSocket of another site or of
//!    another name under the same domain; a way out to another site after our page.
//! 9. **Stay**: after the address was closed or its key changed; after a restart;
//!    after the app was removed, or open to a key no longer, or under another
//!    name, and when it comes back; with a cookie that renews itself.
//!    (And whoever listens on the way: a key sent over plain http.)
//! 10. **Fill the house**: many who say nothing, many who send slowly or without
//!     end, forms without end, for a name that nobody has too; from another
//!     account of this computer; a head full of cookies; one app's guests in the
//!     places of another's.
//!
//! And what has to pass: streams, WebSockets, a large upload.

use super::super::public::COOKIE;
use super::*;

mod ends;
mod fills;
mod plain;
mod stays;
mod visited;

const NAME: &str = "photos.example.org";
/// How a visitor came, as Cloudflare says it.
const HTTPS: &str = "X-Forwarded-Proto: https\r\nCF-Visitor: {\"scheme\":\"https\"}\r\n";
const CLOSED: &str = "This app is closed";

struct Open {
    front: Arc<Front>,
    photos: TestApp,
    notes: TestApp,
    dir: PathBuf,
    key: String,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn keyed(id: &str, at: &TestApp) -> App {
    App {
        who: Who::Keyed,
        public: Some(format!("{id}.example.org")),
        ..installed(id, at)
    }
}

/// Two apps with a name on the internet; the owner opened the first.
fn open() -> Open {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    // Short: a socket's whole path has about a hundred bytes.
    let dir = std::env::temp_dir().join(format!("dt-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (photos, notes) = (app("photos"), app("notes"));
    let front = front(
        Some(ME),
        vec![keyed("photos", &photos), keyed("notes", &notes)],
    );
    front.open(dir.join("front.json"));
    let key = front.open_address("photos").unwrap();
    Open {
        front,
        photos,
        notes,
        dir,
        key,
    }
}

/// A connection on the tunnel's socket, whose other end is `caller`.
fn knock_as(f: &Arc<Front>, caller: Option<Peer>) -> TcpStream {
    let (visitor, there) = pair();
    let f = f.clone();
    std::thread::spawn(move || f.tunnel(Sock::Tcp(there), caller.as_ref()));
    visitor
}

fn send(f: &Arc<Front>, text: &str) -> Got {
    let mut to = knock_as(f, Some(TUNNEL));
    to.write_all(text.as_bytes()).unwrap();
    read(to)
}

/// As Cloudflare hands on a visit from the internet.
fn from(name: &str, first: &str, more: &str) -> String {
    format!(
        "{first} HTTP/1.1\r\nHost: {name}\r\nCF-Connecting-IP: 203.0.113.7\r\n{HTTPS}{more}\r\n"
    )
}

impl Open {
    fn send(&self, text: &str) -> Got {
        send(&self.front, text)
    }

    /// With the key.
    fn get(&self, path: &str, more: &str) -> Got {
        self.send(&from(
            NAME,
            &format!("GET {path}"),
            &format!("{}{more}", self.with()),
        ))
    }

    fn with(&self) -> String {
        format!("X-Door-Key: {}\r\n", self.key)
    }

    /// What our page sends when `key` was typed on it.
    fn types(&self, key: &str, more: &str) -> Got {
        let form = format!("key={key}");
        let own = format!("Origin: https://{NAME}\r\nSec-Fetch-Site: same-origin\r\n");
        let size = format!("Content-Length: {}\r\n", form.len());
        self.send(&(from(NAME, "POST /.door", &format!("{own}{size}{more}")) + &form))
    }

    fn cookie(&self) -> String {
        let got = self.types(&self.key, "");
        assert_eq!(got.number, 303, "{got:?}");
        let set = got.head.split("Set-Cookie: ").nth(1).unwrap();
        set.split(';').next().unwrap().to_string()
    }

    /// Refused with the very bytes that everybody gets, and no app heard of it.
    #[track_caller]
    fn refuses(&self, what: &str, got: &Got) {
        let all = self.send(&from("nothing.example.org", "GET /", ""));
        assert_eq!(got.number, 403, "{what}");
        assert!(got.body.contains(CLOSED));
        assert_eq!((&got.head, &got.body), (&all.head, &all.body), "{what}");
        for app in [&self.photos, &self.notes] {
            let said = app.asked.recv_timeout(Duration::from_millis(30));
            assert!(said.is_err(), "{what}: the app was asked: {said:?}");
        }
    }

    #[track_caller]
    fn takes(&self, what: &str, got: &Got) {
        assert_eq!((got.number, &*got.body), (200, "photos"), "{what}");
        self.photos.asked.recv().unwrap();
    }
}

// 1

#[test]
fn only_the_tunnel_s_own_account_is_heard() {
    let o = open();
    let text = from(NAME, "GET /", &o.with());
    for caller in [
        Some(ME),
        Some(Peer::Uid(0)),
        Some(Peer::Uid(1001)),
        Some(Peer::Sid("S-1-5-18".into())),
        None,
    ] {
        let mut to = knock_as(&o.front, caller.clone());
        // It may be over before this is written.
        let _ = to.write_all(text.as_bytes());
        let mut said = Vec::new();
        let _ = to.read_to_end(&mut said);
        assert!(said.is_empty(), "{caller:?}");
        assert!(o.photos.asked.try_recv().is_err());
    }
    o.takes("the tunnel", &o.send(&text));
}

/// The real socket, while an address is open; the system says whose each end is.
#[cfg(unix)]
#[test]
fn the_socket_is_there_while_an_address_is_open() {
    use std::os::unix::net::UnixStream;
    // Short: a socket's whole path has about a hundred bytes.
    let dir = std::env::temp_dir().join(format!("dt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let photos = app("photos");
    let own = Peer::Uid(crate::os::own_uid().unwrap());
    for (allowed, says) in [(own, "HTTP/1.1 200 "), (Peer::Uid(4_000_000), "")] {
        let mut f = Front::new(Ways {
            caller: Box::new(|_, _| None),
            allowed: Box::new(Allowed::default),
            tunnel: Box::new(move || Allowed {
                peers: vec![allowed.clone()],
            }),
            app: Box::new(to_app),
            away: Box::new(|a| Err(Why::NoHome(a.name.clone()))),
            computer: "desk".into(),
        });
        f.file = OnceLock::from(dir.join("front.json"));
        f.here(vec![keyed("photos", &photos)]);
        let f = Arc::new(f);
        let at = dir.join(super::super::public::SOCKET);
        let mut doors = run::Doors::at(f.clone(), 0, &dir);
        doors.look();
        assert!(!at.exists(), "nothing is open, and the socket is there");
        let key = f.open_address("photos").unwrap();
        doors.look();
        assert_eq!(f.report().problem, None);
        let mut to = UnixStream::connect(&at).unwrap();
        let text = from(NAME, "GET /", &format!("X-Door-Key: {key}\r\n"));
        let _ = to.write_all(text.as_bytes());
        let mut said = String::new();
        let _ = to.read_to_string(&mut said);
        assert!(
            said.starts_with(says) && said.is_empty() == says.is_empty(),
            "{said}"
        );
        f.close_address("photos").unwrap();
        doors.look();
        assert!(UnixStream::connect(&at).is_err());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_name_opens_nothing_at_the_other_doors() {
    let o = open();
    let (_doors, port) = listening_in(&o.front, &o.dir);
    // On this computer, by the person themselves.
    let got = raw(port, &from(NAME, "GET /", &o.with()));
    assert!(got.number >= 400, "{got:?}");
    // Over the home's line, and from the home network.
    for came in [
        Came::Joining,
        Came::Line("notes".into()),
        Came::Network("192.168.1.9".parse().unwrap(), "photos".into()),
    ] {
        let (mut visitor, there) = pair();
        let f = o.front.clone();
        let serving = std::thread::spawn(move || f.serve(Sock::Tcp(there), came));
        let text = from(NAME, "GET /", &o.with());
        visitor.write_all(text.as_bytes()).unwrap();
        assert!(read(visitor).number >= 400);
        serving.join().unwrap();
    }
    assert!(o.photos.asked.try_recv().is_err() && o.notes.asked.try_recv().is_err());
    // And at home it opens as it did, without a key.
    assert_eq!(get(port, "photos", "/", "").body, "photos");
}

// 2

#[test]
fn only_exactly_its_name_is_asked_for() {
    let o = open();
    for host in [
        "",
        "example.org",
        "evil.example",
        "photos",
        "photos.localhost",
        "photos.example.org:443",
        "photos.example.org:80",
        "photos.example.org.",
        "photos.example.org.evil.example",
        "xphotos.example.org",
        "a.photos.example.org",
        "photos.example.org, photos.example.org",
        "photos.example.org@evil.example",
        "photos--desk.example.org",
        "photos.example.org/",
        "phot\u{f6}s.example.org",
        "127.0.0.1",
        "[::1]",
    ] {
        o.refuses(host, &o.send(&from(host, "GET /", &o.with())));
    }
    let none = format!(
        "GET / HTTP/1.1\r\nCF-Connecting-IP: 203.0.113.7\r\n{HTTPS}{}\r\n",
        o.with()
    );
    o.refuses("no name", &o.send(&none));
    for second in [NAME, "notes.example.org"] {
        let two = format!("{}Host: {second}\r\n", o.with());
        o.refuses("two names", &o.send(&from(NAME, "GET /", &two)));
    }
    // A name has no large and small letters.
    o.takes(
        "large",
        &o.send(&from("Photos.Example.ORG", "GET /", &o.with())),
    );
}

#[test]
fn the_plan_and_the_owner_both_open_it() {
    let o = open();
    // Only the plan did.
    let to = from("notes.example.org", "GET /", &o.with());
    o.refuses("not opened by the owner", &o.send(&to));
    // The plan gives it another name later: neither is open.
    let moved = App {
        public: Some("pictures.example.org".into()),
        ..keyed("photos", &o.photos)
    };
    o.front.here(vec![moved]);
    #[cfg(unix)]
    assert!(!o.front.now.lock_ok().any_address(), "a socket for nothing");
    for name in [NAME, "pictures.example.org"] {
        o.refuses(name, &o.send(&from(name, "GET /", &o.with())));
    }
    // A new key opens neither.
    let key = o.front.new_key("photos").unwrap();
    let with = format!("X-Door-Key: {key}\r\n");
    o.refuses(
        "a new key",
        &o.send(&from("pictures.example.org", "GET /", &with)),
    );
    // It is not `keyed`, whatever its name says.
    let o = open();
    for who in [Who::Devices, Who::Invited, Who::Everyone] {
        o.front.here(vec![App {
            who,
            ..keyed("photos", &o.photos)
        }]);
        o.refuses(&format!("{who:?}"), &o.get("/", ""));
    }
    // An app without a name there cannot be opened, nor one that is not here.
    o.front.here(vec![installed("photos", &o.photos)]);
    assert!(o.front.open_address("photos").is_err());
    assert!(o.front.open_address("nothing").is_err());
    o.front.here(vec![keyed("photos", &o.photos)]);
    o.takes("as it was", &o.get("/", ""));
}

#[test]
fn the_home_itself_is_never_there() {
    let o = open();
    o.front.home("daedalus", "Your home", Path::new("/nowhere"));
    o.front.models();
    for host in [
        "daedalus.example.org",
        "daedalus.localhost",
        "daedalus",
        "models.example.org",
        "models.localhost",
        "models",
    ] {
        o.refuses(host, &o.send(&from(host, "GET /", &o.with())));
    }
    for app in ["daedalus", MODELS] {
        assert!(o.front.open_address(app).is_err(), "{app}");
    }
}

// 3

#[test]
fn without_its_key_it_is_closed() {
    let o = open();
    let cookie = o.cookie();
    let word = cookie.split_once('=').unwrap().1;
    let (until, mac) = word.split_once('.').unwrap();
    let theirs = o.front.open_address("notes").unwrap();
    assert_ne!(o.key, theirs);
    let k = &o.key;
    for no in [
        String::new(),
        "X-Door-Key:\r\n".into(),
        format!("X-Door-Key: {}\r\n", &k[..31]),
        format!("X-Door-Key: {k}a\r\n"),
        format!("X-Door-Key: {}\r\n", k.to_uppercase()),
        format!("X-Door-Key: {k}\r\nX-Door-Key: {k}\r\n"),
        format!("X-Door-Key: {theirs}\r\n"),
        format!("X_Door_Key: {k}\r\n"),
        format!("Authorization: Bearer {k}\r\n"),
        format!("Cookie: {COOKIE}={k}\r\n"),
        format!("Cookie: {COOKIE}=\r\n"),
        format!("Cookie: {COOKIE}={until}.\r\n"),
        format!("Cookie: {COOKIE}=9{until}.{mac}\r\n"),
        format!("Cookie: {COOKIE}={until}.{}\r\n", "0".repeat(64)),
        format!("Cookie: door-key={word}\r\n"),
        format!("X-Door-Key: {word}\r\n"),
    ] {
        o.refuses(&no, &o.send(&from(NAME, "GET /", &no)));
    }
    o.refuses(
        "in the address",
        &o.send(&from(NAME, &format!("GET /?key={k}"), "")),
    );
    // Neither opens the app beside it.
    for with in [o.with(), format!("Cookie: {cookie}\r\n")] {
        let got = o.send(&from("notes.example.org", "GET /", &with));
        o.refuses("another app's", &got);
    }
    o.takes("its key", &o.get("/", ""));
    let got = o.send(&from(NAME, "GET /", &format!("Cookie: a=1; {cookie}\r\n")));
    o.takes("its cookie", &got);
}

#[test]
fn the_key_is_typed_once_on_our_page() {
    let o = open();
    let page = o.send(&from(NAME, "GET /album", ""));
    assert!(page.body.contains("action=\"/.door\"") && page.body.contains("type=\"password\""));
    let got = o.types(&o.key, &format!("Referer: https://{NAME}/album?a=1\r\n"));
    assert_eq!(got.number, 303);
    assert!(got
        .head
        .contains(&format!("Location: https://{NAME}/album?a=1\r\n")));
    let set = got.head.split("Set-Cookie: ").nth(1).unwrap();
    let set = set.split("\r\n").next().unwrap();
    assert!(set.starts_with("__Host-door-key="));
    assert!(set.ends_with("; Path=/; Max-Age=2592000; Secure; HttpOnly; SameSite=Lax"));
    assert!(!got.head.contains(&o.key));
    // As a phone types it.
    let typed = format!("+{}%20", o.key.to_uppercase());
    assert_eq!(o.types(&typed, "").number, 303);
    for no in ["", "x", &o.key[1..], &format!("&key={}", o.key)] {
        o.refuses(no, &o.types(no, ""));
    }
}

// 4

#[test]
fn a_path_leads_to_no_page_of_ours() {
    let o = open();
    let paths = [
        "/%2edoor",
        "/.doo%72",
        "//.door",
        "/./.door",
        "/x/../.door",
        "/.door/",
        "/.door?key=x",
        "/.DOOR",
        "/api/device/pair/claim",
        "//api/device/pair/claim",
        "/api/session",
        "/access/setup",
        "/v1/models",
    ];
    for path in paths {
        for how in ["GET", "POST"] {
            let first = format!("{how} {path}");
            o.refuses(&first, &o.send(&from(NAME, &first, "")));
            // With the key it is the app's own path, as it was written.
            let got = o.send(&from(NAME, &first, &o.with()));
            assert_eq!(got.body, "photos", "{first}");
            assert_eq!(o.photos.asked.recv().unwrap(), format!("{first} HTTP/1.1"));
        }
    }
}

// 5

#[test]
fn a_request_that_can_be_read_in_two_ways_is_refused() {
    let o = open();
    let with = o.with();
    let ip = format!("CF-Connecting-IP: 203.0.113.7\r\n{HTTPS}");
    let head = format!("Host: {NAME}\r\n{ip}{with}");
    for text in [
        format!("POST / HTTP/1.1\r\n{head}Content-Length: 4\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n"),
        format!("POST / HTTP/1.1\r\n{head}Content-Length: 4\r\nContent-Length: 5\r\n\r\nabcde"),
        format!("POST / HTTP/1.1\r\n{head}Content-Length: +4\r\n\r\nabcd"),
        format!("POST / HTTP/1.1\r\n{head}Transfer-Encoding: chunked, identity\r\n\r\n0\r\n\r\n"),
        format!("POST / HTTP/1.1\r\n{head}Transfer-Encoding : chunked\r\n\r\n0\r\n\r\n"),
        format!("GET / HTTP/1.1\r\n{head}A: b\nX-Forwarded-For: 127.0.0.1\r\n\r\n"),
        format!("GET / HTTP/1.1\r\n{head}A: b\r\n c\r\n\r\n"),
        format!("GET / HTTP/1.1\r\n{head}A: b\rc\r\n\r\n"),
        format!("GET / HTTP/1.1\r\n{head}A: b\0c\r\n\r\n"),
        format!("GET / HTTP/1.1\r\n:authority: {NAME}\r\n{head}\r\n"),
        format!("GET / HTTP/1.1\r\n:authority: {NAME}\r\n{ip}{with}\r\n"),
        "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".into(),
        format!("GET / HTTP/2\r\n{head}\r\n"),
        format!("GET / HTTP/3\r\n{head}\r\n"),
        format!("GET http://{NAME}/ HTTP/1.1\r\n{head}\r\n"),
        format!("GET http://notes.example.org/ HTTP/1.1\r\n{head}\r\n"),
        format!("CONNECT {NAME}:443 HTTP/1.1\r\n{head}\r\n"),
        format!("GET  / HTTP/1.1\r\n{head}\r\n"),
        format!("GET /a b HTTP/1.1\r\n{head}\r\n"),
        format!("GET /\u{e9} HTTP/1.1\r\n{head}\r\n"),
        format!("GET / HTTP/1.1\r\n{head}A: {}\r\n\r\n", "x".repeat(70_000)),
    ] {
        let what: String = text.chars().take(300).collect();
        o.refuses(&what, &o.send(&text));
    }
}

#[test]
fn nothing_goes_in_behind_or_inside_a_request() {
    let o = open();
    // A second one, that nobody checked.
    let second = from("notes.example.org", "GET /second", "");
    let got = o.send(&(from(NAME, "GET /", &o.with()) + &second));
    o.takes("the first", &got);
    let post = from(
        NAME,
        "POST /",
        &format!("{}Content-Length: 2\r\n", o.with()),
    );
    o.takes("a sized one", &o.send(&(post + "ab" + &second)));
    // HTTP/2 over the same connection.
    for to in [
        "h2c",
        "H2C",
        "h2c, websocket",
        "websocket, h2c",
        "websocket\r\nUpgrade: h2c",
    ] {
        let more = format!(
            "Connection: Upgrade, HTTP2-Settings\r\nHTTP2-Settings: AAAA\r\nUpgrade: {to}\r\n"
        );
        let got = o.get("/echo", &more);
        let said = got.body.to_lowercase();
        assert!(got.number == 200, "{to}: {got:?}");
        assert!(
            !said.contains("h2c") && !said.contains("http2-settings"),
            "{to}: {said}"
        );
        o.photos.asked.recv().unwrap();
    }
    let said = o.photos.asked.recv_timeout(Duration::from_millis(100));
    assert!(said.is_err(), "{said:?}");
    assert!(o.notes.asked.try_recv().is_err());
}

// 6

#[test]
fn a_visitor_is_from_where_cloudflare_says_and_never_from_home() {
    let o = open();
    let says = |ip: &str| {
        format!(
            "GET / HTTP/1.1\r\nHost: {NAME}\r\n{HTTPS}{ip}{}\r\n",
            o.with()
        )
    };
    o.refuses("nothing said", &o.send(&says("")));
    for ip in [
        "",
        "x",
        "127.0.0.1",
        "::1",
        "::ffff:127.0.0.1",
        "10.0.0.4",
        "172.16.3.1",
        "192.168.1.20",
        "169.254.1.1",
        "::ffff:192.168.1.20",
        "fd00::1",
        "fe80::1",
        "203.0.113.7, 127.0.0.1",
        "203.0.113.7:80",
        "0.0.0.0",
        "::",
    ] {
        o.refuses(ip, &o.send(&says(&format!("CF-Connecting-IP: {ip}\r\n"))));
    }
    let twice = "CF-Connecting-IP: 203.0.113.7\r\ncf-connecting-ip: 203.0.113.8\r\n";
    o.refuses("said twice", &o.send(&says(twice)));
    // Another header says nothing of it.
    let other = "X-Forwarded-For: 203.0.113.7\r\nCF_Connecting_IP: 203.0.113.7\r\n";
    o.refuses("in another header", &o.send(&says(other)));
    o.takes("IPv6", &o.send(&says("CF-Connecting-IP: 2001:db8::7\r\n")));
}

#[test]
fn the_app_hears_what_we_say_of_a_visitor_and_not_what_they_do() {
    let o = open();
    let lies = "X-Forwarded-For: 127.0.0.1\r\nx-forwarded-for: 127.0.0.2\r\nX_Forwarded_For: 127.0.0.3\r\n\
        X-Forwarded-Host: evil.example\r\nX_Forwarded_Proto: gopher\r\nX-Forwarded-User: admin\r\n\
        X_Forwarded-User: admin\r\nX-Forwarded-Prefix: /evil\r\nForwarded: for=127.0.0.4\r\n\
        X-Real-IP: 127.0.0.5\r\nX_Real_IP: 127.0.0.5\r\nX-Client-IP: 127.0.0.6\r\nTrue-Client-IP: 127.0.0.7\r\n\
        X-Cluster-Client-IP: 127.0.0.8\r\nCF_Visitor: evil\r\nCF-Ray: evil\r\nCF_IPCountry: evil\r\n\
        Cf-Access-Authenticated-User-Email: admin\r\nCDN-Loop: evil\r\n\
        Remote-User: admin\r\nRemote_User: admin\r\nRemote-Groups: admin\r\nX-Remote-User: admin\r\n\
        X-WEBAUTH-USER: admin\r\nX-Authentik-Username: admin\r\nX-Auth-Request-Email: admin\r\n\
        Remote.User: admin\r\nRemote~User: admin\r\n_Remote_User_: admin\r\nX-WebAuth.User: admin\r\n\
        X.Forwarded.For: 127.0.0.9\r\n-X-Real+IP: 127.0.0.9\r\nX.Door.Key: evil\r\n\
        X-Forwarded: for=127.0.0.9\r\nClient-IP: 127.0.0.9\r\nX-Original-URL: /evil\r\nX-Rewrite-URL: /evil\r\n\
        Connection: close, X-Own\r\nX-Own: admin\r\nProxy-Authorization: admin\r\nAccept-Language: es\r\n";
    let got = o.get("/echo", lies);
    assert_eq!(got.number, 200);
    let heard = got.body.to_lowercase().replace('_', "-");
    for gone in ["127.0.0", "evil", "gopher", "admin", "cf-", "x-own"] {
        assert!(!heard.contains(gone), "{gone}: {heard}");
    }
    for ours in [
        "x-forwarded-for: 203.0.113.7",
        "x-forwarded-host: photos.example.org",
        "x-forwarded-proto: https",
        "host: photos.example.org",
        "accept-language: es",
    ] {
        let said = heard.lines().filter(|l| *l == ours).count();
        assert_eq!(said, 1, "{ours}: {heard}");
    }
    assert_eq!(heard.matches("x-forwarded-").count(), 3, "{heard}");
}
