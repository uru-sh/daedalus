//! Whoever knocks from the internet (../public.rs). What they may try, written
//! before the code, each with its test below:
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
//! 9. **Stay**: after the address was closed or its key changed; after a restart.
//! 10. **Fill the house**: many who say nothing, many who send slowly or without
//!     end, forms without end.
//!
//! And what has to pass: streams, WebSockets, a large upload.

use super::super::public::{COOKIE, KNOCKING, SENDING};
use super::*;

const NAME: &str = "photos.example.org";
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
    format!("{first} HTTP/1.1\r\nHost: {name}\r\nCF-Connecting-IP: 203.0.113.7\r\n{more}\r\n")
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
        to.write_all(text.as_bytes()).unwrap();
        o.refuses(&format!("{caller:?}"), &read(to));
    }
    o.takes("the tunnel", &o.send(&text));
}

#[cfg(unix)]
#[test]
fn an_account_that_is_not_there_or_is_root_is_nobody() {
    assert!(crate::os::account_allowed("no-such-account")
        .peers
        .is_empty());
    assert!(crate::os::account_allowed("root").peers.is_empty());
    assert!(crate::os::account_allowed("a\0b").peers.is_empty());
    let daemon = crate::os::account_allowed("daemon").peers;
    assert_eq!(daemon, [Peer::Uid(1)]);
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
    for (allowed, number) in [(own, 200), (Peer::Uid(4_000_000), 403)] {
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
        to.write_all(text.as_bytes()).unwrap();
        let mut said = String::new();
        to.read_to_string(&mut said).unwrap();
        assert!(said.starts_with(&format!("HTTP/1.1 {number} ")), "{said}");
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
        "GET / HTTP/1.1\r\nCF-Connecting-IP: 203.0.113.7\r\n{}\r\n",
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
    let ip = "CF-Connecting-IP: 203.0.113.7\r\n";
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
    let says = |ip: &str| format!("GET / HTTP/1.1\r\nHost: {NAME}\r\n{ip}{}\r\n", o.with());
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
        X-Forwarded-Host: evil.example\r\nX-Forwarded-Proto: gopher\r\nX-Forwarded-User: admin\r\n\
        X_Forwarded-User: admin\r\nX-Forwarded-Prefix: /evil\r\nForwarded: for=127.0.0.4\r\n\
        X-Real-IP: 127.0.0.5\r\nX_Real_IP: 127.0.0.5\r\nX-Client-IP: 127.0.0.6\r\nTrue-Client-IP: 127.0.0.7\r\n\
        X-Cluster-Client-IP: 127.0.0.8\r\nCF-Visitor: evil\r\nCF-Ray: evil\r\nCF_IPCountry: evil\r\n\
        Cf-Access-Authenticated-User-Email: admin\r\nCDN-Loop: evil\r\n\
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
fn going_on(o: &Open) -> [BufReader<TcpStream>; 2] {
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
fn ends(visits: [BufReader<TcpStream>; 2]) {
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

#[test]
fn strangers_take_no_place_of_the_home_s_nor_of_whoever_has_the_key() {
    let o = open();
    let (_doors, port) = listening_in(&o.front, &o.dir);
    let wait = |of: &AtomicUsize, n: usize| {
        let at = Instant::now();
        while of.load(Ordering::Acquire) != n {
            assert!(at.elapsed() < Duration::from_secs(5), "{of:?}, not {n}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let places = &o.front.places;
    // Forms that never come, and refused ones who send without end.
    let form = from(NAME, "POST /.door", "Content-Length: 900\r\n");
    let slow: Vec<_> = (0..SENDING)
        .map(|_| {
            let mut to = knock_as(&o.front, Some(TUNNEL));
            to.write_all(form.as_bytes()).unwrap();
            to
        })
        .collect();
    wait(&places.sending, SENDING);
    o.refuses("one form more", &o.types(&o.key, ""));
    o.takes("with the key", &o.get("/", ""));
    // Whoever says nothing.
    let silent: Vec<_> = (0..KNOCKING)
        .map(|_| knock_as(&o.front, Some(TUNNEL)))
        .collect();
    wait(&places.knocking, KNOCKING);
    let more = read(knock_as(&o.front, Some(TUNNEL)));
    assert_eq!((more.number, more.body.contains(CLOSED)), (403, true));
    // The home's own visits do not notice.
    assert_eq!(o.front.open.load(Ordering::Acquire), 0);
    assert_eq!(get(port, "photos", "/", "").body, "photos");
    o.photos.asked.recv().unwrap();
    drop((slow, silent));
    wait(&places.knocking, 0);
    wait(&places.sending, 0);
    o.takes("after them", &o.get("/", ""));
}

#[test]
fn whoever_was_let_in_takes_no_stranger_s_place() {
    let o = open();
    let visits = going_on(&o);
    let places = &o.front.places;
    assert_eq!(places.knocking.load(Ordering::Acquire), 0);
    assert_eq!(places.guests.load(Ordering::Acquire), 2);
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
    let endless = parts + &"40\r\n".to_string() + &"x".repeat(64) + "\r\n";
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
