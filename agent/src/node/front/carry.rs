//! One visit carried to the app and back, part by part. One request to a
//! connection: what follows it on the same one is never read as another,
//! which nobody would have checked.

use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::http::{Body, Head, Reader};
use super::page::NOT_KEPT;
use super::public::{COOKIE, HEADER, HSTS};
use crate::net::Sock;
use crate::util::LockExt;

/// How long nothing may pass in either direction: a film paused, a page that
/// waits for news.
pub const IDLE: Duration = Duration::from_secs(3600);
/// How often that is looked at.
const LOOK: Duration = Duration::from_secs(30);
/// An app that is asked to change the protocol answers at once.
const CHANGE: Duration = Duration::from_secs(30);
/// How long the last words have to arrive before the connection is cut.
const LAST: Duration = Duration::from_secs(1);

/// When something last passed, for the two directions together, and whether
/// the visit is over.
#[derive(Clone)]
pub struct Beat(Arc<(Mutex<Instant>, AtomicBool)>);

impl Beat {
    pub fn new() -> Self {
        Self(Arc::new((
            Mutex::new(Instant::now()),
            AtomicBool::new(false),
        )))
    }
    pub fn now(&self) {
        *self.0 .0.lock_ok() = Instant::now();
    }
    pub fn still(&self) -> bool {
        !self.over() && self.0 .0.lock_ok().elapsed() < IDLE
    }
    /// Nothing more is read. What a visitor still sends has to stay unread:
    /// that is what makes the system cut a full connection. Emptied after its
    /// end, it leaves the visitor waiting for a minute or more.
    pub fn end(&self) {
        self.0 .1.store(true, Ordering::Release);
    }
    pub fn over(&self) -> bool {
        self.0 .1.load(Ordering::Acquire)
    }
}

/// What the last computer on the way does, which the app hears of.
pub struct Last<'a> {
    /// Whom it says the visit is from.
    pub from: String,
    /// The app shares its name in the browser with others (an address of the
    /// home network): its cookies carry this in front.
    pub mark: Option<&'a str>,
    /// It came from the internet: over https, and nobody on the way may keep
    /// what is answered.
    pub public: bool,
}

fn hop(name: &str) -> bool {
    [
        "connection",
        "keep-alive",
        "proxy-connection",
        "proxy-authorization",
        "proxy-authenticate",
        "te",
        "trailer",
        "upgrade",
    ]
    .iter()
    .any(|h| name.eq_ignore_ascii_case(h))
}

/// Drops what is between two connections alone.
fn clean(head: &mut Head) {
    let named: Vec<String> = head
        .all("connection")
        .flat_map(|v| v.split(|b| *b == b','))
        .map(|w| String::from_utf8_lossy(w.trim_ascii()).into_owned())
        // Never what says where the body ends.
        .filter(|w| {
            ![
                "content-length",
                "transfer-encoding",
                "host",
                "cookie",
                "origin",
            ]
            .iter()
            .any(|k| w.eq_ignore_ascii_case(k))
        })
        .collect();
    head.drop(|n| hop(n) || named.iter().any(|w| w.eq_ignore_ascii_case(n)));
}

/// What nobody but the last computer says to an app, and the key of its address,
/// which is ours. Many apps read every sign that is no letter or digit as one.
fn told_by_the_front(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let name = name.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let name = name.trim_matches('-');
    let ours = [
        "forwarded",
        "x-forwarded",
        "x-real-ip",
        "client-ip",
        "x-client-ip",
        "x-cluster-client-ip",
        "true-client-ip",
        "cdn-loop",
        "x-original-url",
        "x-rewrite-url",
        HEADER,
    ];
    // Of Cloudflare, and what a sign-in before an app says of who came.
    let begin = [
        "x-forwarded-",
        "cf-",
        "remote-",
        "x-remote-",
        "x-webauth-",
        "x-auth-request-",
        "x-authentik-",
    ];
    begin.iter().any(|b| name.starts_with(b)) || ours.contains(&name)
}

/// Whether `name=value` is the cookie of our own page.
fn ours(cookie: &[u8]) -> bool {
    let name = cookie.split(|b| *b == b'=').next().unwrap_or_default();
    name.trim_ascii() == COOKIE.as_bytes()
}

/// The cookies of a request without ours.
fn theirs(value: &[u8]) -> Vec<u8> {
    let all = value.split(|b| *b == b';').map(<[u8]>::trim_ascii);
    all.filter(|c| !ours(c))
        .collect::<Vec<_>>()
        .join(&b"; "[..])
}

/// A cookie of the app's answer: for its own name alone, never for every
/// `localhost` or a whole domain.
pub fn cookie(value: &[u8], mark: Option<&str>) -> Vec<u8> {
    let wide = |part: &&[u8]| {
        let name = part.split(|b| *b == b'=').next().unwrap_or_default();
        !name.trim_ascii().eq_ignore_ascii_case(b"domain")
    };
    let mut parts = value.split(|b| *b == b';');
    let mut out = mark.unwrap_or_default().as_bytes().to_vec();
    out.extend_from_slice(parts.next().unwrap_or_default().trim_ascii());
    for part in parts.filter(wide) {
        out.push(b';');
        out.extend_from_slice(part);
    }
    out
}

/// The cookies of a request that carry the app's mark, without it.
pub fn marked(value: &[u8], mark: &str) -> Vec<u8> {
    let own = value
        .split(|b| *b == b';')
        .filter_map(|c| c.trim_ascii().strip_prefix(mark.as_bytes()));
    own.collect::<Vec<_>>().join(&b"; "[..])
}

/// Whether the request asks for another protocol, a WebSocket's.
fn change(head: &Head, body: Body) -> Option<String> {
    let to = head.one("upgrade")?;
    let asks = head.says("connection", "upgrade") && head.first[0] == "GET" && body == Body::None;
    // HTTP/2 inside it would be requests that nobody checked.
    (asks && !head.says("upgrade", "h2c")).then(|| to.to_string())
}

/// The request to the app, its answer back. An error only while nothing was
/// said to the visitor yet, who then gets our page.
pub fn carry(
    mut visitor: Reader,
    mut head: Head,
    body: Body,
    app: Sock,
    last: Option<&Last>,
) -> io::Result<()> {
    let beat = Beat::new();
    let mut back = visitor.sock.try_clone()?;
    let mut app_in = app.try_clone()?;
    for sock in [&back, &app] {
        sock.set_read_timeout(Some(LOOK))?;
        sock.set_write_timeout(Some(IDLE))?;
        let _ = sock.set_nodelay();
    }
    visitor.beat(&beat);
    let mut answers = Reader::new(app);
    answers.beat(&beat);

    let change = change(&head, body);
    let method = head.first[0].clone();
    clean(&mut head);
    head.drop(told_by_the_front);
    if head
        .all("cookie")
        .any(|v| v.split(|b| *b == b';').any(ours))
    {
        for (_, value) in
            (head.headers.iter_mut()).filter(|(n, _)| n.eq_ignore_ascii_case("cookie"))
        {
            *value = theirs(value);
        }
        head.headers
            .retain(|(n, v)| !n.eq_ignore_ascii_case("cookie") || !v.is_empty());
    }
    if let Some(last) = last {
        if let Some(mark) = last.mark {
            let own: Vec<Vec<u8>> = head.all("cookie").map(|v| marked(v, mark)).collect();
            head.drop(|n| n.eq_ignore_ascii_case("cookie"));
            let own = own.into_iter().filter(|v| !v.is_empty());
            head.headers.extend(own.map(|v| ("Cookie".to_string(), v)));
        }
        let host = head.one("host").unwrap_or_default().to_string();
        head.put("X-Forwarded-For", &last.from);
        head.put("X-Forwarded-Host", &host);
        head.put(
            "X-Forwarded-Proto",
            if last.public { "https" } else { "http" },
        );
    }
    match &change {
        Some(to) => {
            head.put("Connection", "Upgrade");
            head.put("Upgrade", to);
        }
        None => head.put("Connection", "close"),
    }
    head.send(&mut app_in)?;

    // What the visitor sends goes up beside what comes down.
    let (over, ended) = mpsc::channel::<()>();
    let mut up = Some(move |raw: bool| {
        let _over = over;
        if raw {
            let _ = visitor.body(Body::ToTheEnd, &mut app_in);
            let _ = app_in.shutdown(Shutdown::Write);
            return;
        }
        let went = visitor.body(body, &mut app_in);
        if let Err(e) = &went {
            if e.kind() == ErrorKind::InvalidData {
                let _ = app_in.shutdown(Shutdown::Both);
            }
        }
        // An app may answer before it has read all; and a visitor who hangs
        // up ends what the app does for them.
        visitor.drain(went.is_ok());
        let _ = app_in.shutdown(Shutdown::Both);
    });
    let mut start = |raw: bool| -> io::Result<()> {
        if let Some(up) = up.take() {
            let thread = std::thread::Builder::new().name("front-up".into());
            thread.spawn(move || up(raw))?;
        }
        Ok(())
    };
    if change.is_none() {
        start(false)?;
    }

    let cut = answers.sock.try_clone()?;
    let mut said = false;
    let mut down = || -> io::Result<()> {
        loop {
            let within = change.as_ref().map(|_| CHANGE);
            let mut head = answers.head(within)?.ok_or(ErrorKind::UnexpectedEof)?;
            answers.sock.set_read_timeout(Some(LOOK))?;
            let (number, body) = head.answer(&method)?;
            let raw = number == 101;
            if raw && change.is_none() {
                return Err(ErrorKind::InvalidData.into());
            }
            clean(&mut head);
            let mark = last.and_then(|l| l.mark);
            head.headers
                .retain(|(n, v)| !n.eq_ignore_ascii_case("set-cookie") || !ours(v));
            if last.is_some_and(|l| l.public) {
                head.drop(|n| {
                    [NOT_KEPT, "cdn-cache-control", "strict-transport-security"]
                        .iter()
                        .any(|own| n.eq_ignore_ascii_case(own))
                });
                head.put(NOT_KEPT, "no-store");
                // An app's own may speak for names beside it.
                head.put("Strict-Transport-Security", HSTS);
            }
            for (name, value) in &mut head.headers {
                if name.eq_ignore_ascii_case("set-cookie") {
                    *value = cookie(value, mark);
                }
            }
            match &change {
                Some(to) if raw => {
                    head.put("Connection", "Upgrade");
                    head.put("Upgrade", to);
                }
                _ if number >= 200 => head.put("Connection", "close"),
                _ => {}
            }
            said = true;
            head.send(&mut back)?;
            if raw || number >= 200 {
                start(raw)?;
                return answers.body(if raw { Body::ToTheEnd } else { body }, &mut back);
            }
        }
    };
    let went = down();
    if went.is_ok() {
        let _ = back.shutdown(Shutdown::Write);
        let _ = ended.recv_timeout(LAST);
    }
    beat.end();
    let _ = cut.shutdown(Shutdown::Both);
    if !said {
        // The visitor is still there for our page.
        return went;
    }
    let _ = back.shutdown(Shutdown::Both);
    Ok(())
}

/// Reads one line of at most `longest` bytes and nothing after it: what
/// follows is the visit's.
pub fn line(from: &mut Sock, longest: usize, within: Duration) -> io::Result<String> {
    let until = Instant::now() + within;
    let (mut line, mut byte) = (Vec::new(), [0]);
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        from.set_read_timeout(Some(left))?;
        match from.read(&mut byte) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(_) if byte[0] == b'\n' => break,
            Ok(_) if line.len() < longest => line.push(byte[0]),
            Ok(_) => return Err(ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Err(ErrorKind::TimedOut.into()),
            Err(e) => return Err(e),
        }
    }
    from.set_read_timeout(None)?;
    String::from_utf8(line).map_err(|_| ErrorKind::InvalidData.into())
}

/// Asks an app for `path`, as the runner does to know that it is up: whether
/// its answer is under 500.
pub fn answers(mut app: Sock, path: &str) -> bool {
    let within = Duration::from_secs(5);
    let _ = app.set_write_timeout(Some(within));
    let ask = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    app.write_all(ask.as_bytes()).is_ok()
        && matches!(Reader::new(app).head(Some(within)), Ok(Some(head))
            if head.answer("GET").is_ok_and(|(number, _)| number < 500))
}
