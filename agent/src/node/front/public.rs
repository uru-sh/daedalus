//! An app's address on the internet (card 10.8): a visit that comes in through
//! this computer's tunnel.
//!
//! ```text
//! anybody → Cloudflare → cloudflared → run/tunnel.sock → here → the app
//! ```
//!
//! **Closed unless three things are so.** The plan gives the app a name and
//! says `keyed`; the owner opened that very name on this computer
//! (`Front::open_address`), which no plan can do; and the visit brings the
//! app's key. `decide::decide` says so, as for every other visit.
//!
//! **The key** is 160 random bits made here. A program sends it with each
//! request (`X-Door-Key`). A browser types it once on our page and has a cookie
//! for 30 days: not the key, but a word made with it, so that a new key ends
//! every cookie. Neither gets to the app (carry.rs), nor to the log.
//!
//! **Whoever is refused**, for whatever reason, gets the same bytes. They name
//! no app, no version and nobody, and say nothing of what was wrong.
//!
//! **The places here are counted apart** from those of the home's own visits,
//! and those of strangers from those of whoever brought the key.
//!
//! **What was let in ends** with its address or its key: `close_address` and
//! `new_key` cut it.

use std::fmt;
use std::io::{self, ErrorKind, Write};
use std::net::Shutdown;
use std::sync::atomic::AtomicUsize;
use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use super::carry::Last;
use super::decide::{self, From, Named};
use super::http::{Body, Head, Reader};
use super::page::{person, NOT_KEPT, STYLE};
use super::{leave, App, Front, Now, Slot, Why, HEAD};
use crate::ipc::deadline::Deadline;
use crate::ipc::door::Peer;
use crate::net::Sock;
use crate::util::LockExt;

/// Where the tunnel's program finds the front, below the data folder.
pub const SOCKET: &str = "run/tunnel.sock";
/// The account that program runs as, and nothing else does. Nobody else is
/// heard on the socket, root neither.
pub const ACCOUNT: &str = if cfg!(target_os = "macos") {
    "_uru-tunnel"
} else {
    "uru-tunnel"
};

/// What a program sends the key in.
pub const HEADER: &str = "x-door-key";
/// `__Host-`: a browser takes it from this very name alone, never from
/// another one under the same domain.
pub const COOKIE: &str = "__Host-door-key";
const COOKIE_LASTS: u64 = 30 * 24 * 60 * 60;
/// Where our page sends what was typed. The one path of an app that is ours,
/// written in this one way.
const TYPED: &str = "/.door";
/// The longest form with a key in it.
const FORM: usize = 1024;

/// Visits at once whose request is not read yet: a moment for each.
pub(super) const KNOCKING: usize = 128;
/// Refused ones that are still sending, and keys on their way.
pub(super) const SENDING: usize = 16;
/// Visits that brought the key. A browser asks for a hundred things at once
/// here, where at home it asks for six.
const GUESTS: usize = 256;

#[derive(Default)]
pub(super) struct Places {
    pub knocking: AtomicUsize,
    pub sending: AtomicUsize,
    pub guests: AtomicUsize,
}

/// The key of one app's address.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct Key(String);

/// So that no log and no message ever has one.
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

impl Key {
    /// 32 letters and digits of five random bits each, none easily taken for
    /// another.
    fn make() -> Self {
        let mut bits = [0; 32];
        OsRng.fill_bytes(&mut bits);
        let letter = |b: u8| char::from(b"abcdefghijklmnopqrstuvwxyz234567"[usize::from(b & 31)]);
        Self(bits.into_iter().map(letter).collect())
    }

    fn is(&self, said: &str) -> bool {
        self.0.as_bytes().ct_eq(said.as_bytes()).into()
    }

    /// The word a browser keeps, good for this name until `until`.
    fn word(&self, name: &str, until: u64) -> String {
        #[expect(clippy::expect_used, reason = "HMAC takes a key of any length")]
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(self.0.as_bytes()).expect("a key");
        mac.update(format!("{name}\n{until}").as_bytes());
        format!("{until}.{}", hex::encode(mac.finalize().into_bytes()))
    }

    fn is_word(&self, said: &str, name: &str, now: u64) -> bool {
        let until = said.split('.').next().and_then(|u| u.parse().ok());
        until.is_some_and(|until| {
            let own = self.word(name, until);
            now < until && bool::from(own.as_bytes().ct_eq(said.as_bytes()))
        })
    }
}

/// What this computer keeps of an app's address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Address {
    /// The one that was opened. Another name the plan gives later is not.
    name: String,
    open: bool,
    key: Key,
}

impl Address {
    /// Whether this request opens it: with the key in its header, as it was
    /// typed on our page, or with our cookie.
    pub fn opens(&self, head: &Head, typed: Option<&str>) -> bool {
        self.opens_at(head, typed, now())
    }

    fn opens_at(&self, head: &Head, typed: Option<&str>, now: u64) -> bool {
        let mut cookies = (head.all("cookie"))
            .flat_map(|v| v.split(|b| *b == b';'))
            .filter_map(|c| std::str::from_utf8(c.trim_ascii()).ok()?.split_once('='))
            .filter(|(name, _)| *name == COOKIE);
        self.open
            && (typed.is_some_and(|k| self.key.is(k))
                || head.one(HEADER).is_some_and(|k| self.key.is(k))
                || cookies.any(|(_, word)| self.key.is_word(word, &self.name, now)))
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(u64::MAX, |d| d.as_secs())
}

/// A visit that was let in, and its two ends once it has them.
pub(super) struct Guest {
    number: u64,
    app: String,
    ends: Vec<Sock>,
}

impl Now {
    /// This app's address, while the plan and this computer agree on it.
    fn address(&self, app: &App) -> Option<&Address> {
        let kept = self.kept.public.get(&app.id)?;
        (app.public.as_ref() == Some(&kept.name)).then_some(kept)
    }

    /// Whether anything here is open to the internet.
    #[cfg(unix)]
    pub(super) fn any_address(&self) -> bool {
        let mut own = self.here.iter().filter_map(|a| self.address(a));
        own.any(|a| a.open)
    }

    /// Every visit to this app that came from the internet ends.
    fn cut(&mut self, app: &str) {
        self.guests.retain(|g| {
            let stays = g.app != app;
            if !stays {
                g.ends
                    .iter()
                    .for_each(|end| drop(end.shutdown(Shutdown::Both)));
            }
            stays
        });
    }
}

/// A guest's line in `Now::guests`, gone when dropped.
struct LetIn<'a>(&'a Front, u64);
impl LetIn<'_> {
    /// The app's end is cut with the visitor's from now on; an error when it
    /// was over before.
    fn holds(&self, app: &Sock) -> io::Result<()> {
        let end = app.try_clone()?;
        let mut now = self.0.now.lock_ok();
        let own = now.guests.iter_mut().find(|g| g.number == self.1);
        own.ok_or(ErrorKind::ConnectionAborted)?.ends.push(end);
        Ok(())
    }
}
impl Drop for LetIn<'_> {
    fn drop(&mut self) {
        self.0.now.lock_ok().guests.retain(|g| g.number != self.1);
    }
}

/// What a visitor hears from us.
enum Said {
    /// Nothing: they are gone.
    Nothing,
    /// The one page of whoever is refused.
    Closed,
    /// The key was typed: the cookie, and where to go on.
    In { word: String, to: String },
    /// They brought the key, and the app is not to be had.
    Why(Why, bool),
}

impl Front {
    /// Opens this app's address to whoever brings its key, and says the key:
    /// the one it had, or a new one.
    pub fn open_address(&self, app: &str) -> Result<String, String> {
        self.change(app, |name, had| Address {
            name,
            open: true,
            key: had.map_or_else(Key::make, |a| a.key.clone()),
        })
    }

    /// Another key: the old one, every cookie and every visit made with it are
    /// over. What was closed stays closed.
    pub fn new_key(&self, app: &str) -> Result<String, String> {
        let key = self.change(app, |name, had| Address {
            open: had.is_some_and(|a| a.open && a.name == name),
            name,
            key: Key::make(),
        })?;
        self.now.lock_ok().cut(app);
        Ok(key)
    }

    /// The key again, for the owner's next phone.
    pub fn key(&self, app: &str) -> Option<String> {
        let now = self.now.lock_ok();
        now.kept.public.get(app).map(|a| a.key.0.clone())
    }

    /// Nobody comes in from the internet from now on, and whoever is in goes.
    /// An error says that it is closed and will not stay so over a restart.
    pub fn close_address(&self, app: &str) -> Result<(), String> {
        let mut now = self.now.lock_ok();
        if let Some(address) = now.kept.public.get_mut(app) {
            address.open = false;
        }
        now.cut(app);
        self.write(&now.kept).map_err(|e| {
            format!("it is closed, but that could not be kept: it opens again when Daedalus starts again ({e})")
        })
    }

    /// Kept before it counts.
    fn change(
        &self,
        app: &str,
        to: impl FnOnce(String, Option<&Address>) -> Address,
    ) -> Result<String, String> {
        let mut now = self.now.lock_ok();
        let found = now.here.iter().find(|a| a.id == app);
        let found = found.ok_or_else(|| format!("there is no app {app} on this computer"))?;
        let name = found.public.clone();
        let name = name.ok_or_else(|| format!("{} has no address on the internet", found.name))?;
        let address = to(name, now.kept.public.get(app));
        let key = address.key.0.clone();
        let mut kept = now.kept.clone();
        kept.public.insert(app.into(), address);
        self.write(&kept)
            .map_err(|e| format!("it could not be kept: {e}"))?;
        now.kept = kept;
        Ok(key)
    }

    /// One connection on the tunnel's socket, to its end. `caller`: whose the
    /// other end is, as the system says.
    pub fn tunnel(&self, sock: Sock, caller: Option<&Peer>) {
        let Ok(mut back) = sock.try_clone() else {
            return;
        };
        let _ = back.set_write_timeout(Some(HEAD));
        let mut sends = false;
        let sent = match self.knock(sock, caller, &mut sends) {
            Ok(()) | Err(Said::Nothing) => return,
            Err(Said::Closed) => back.write_all(closed().as_bytes()),
            Err(Said::In { word, to }) => back.write_all(went_in(&word, &to).as_bytes()),
            Err(Said::Why(why, person)) => why.send(person, &mut back),
        };
        let slot = (sends && sent.is_ok()).then(|| Slot::take(&self.places.sending, SENDING));
        if slot.flatten().is_some() {
            leave(&mut back);
        }
        let _ = back.shutdown(Shutdown::Both);
    }

    /// `sends`: they may still be sending what nobody reads.
    fn knock(&self, sock: Sock, caller: Option<&Peer>, sends: &mut bool) -> Result<(), Said> {
        let mut place = Slot::take(&self.places.knocking, KNOCKING);
        if place.is_none() {
            return Err(Said::Closed);
        }
        let mut visitor = Reader::new(sock);
        let head = match visitor.head(Some(HEAD)) {
            Ok(Some(head)) => head,
            Err(e) if e.kind() == ErrorKind::InvalidData => {
                *sends = true;
                return Err(Said::Closed);
            }
            _ => return Err(Said::Nothing),
        };
        let body = head.request();
        *sends = !matches!(body, Ok(Body::None));
        let body = body.map_err(|_| Said::Closed)?;
        let typed = if head.first[0] == "POST" && head.first[1] == TYPED {
            place = Slot::take(&self.places.sending, SENDING);
            if place.is_none() {
                return Err(Said::Closed);
            }
            let key = typed(&mut visitor, body).ok_or(Said::Closed)?;
            // All of it was read.
            *sends = false;
            Some(key)
        } else {
            None
        };

        let (app, address, guest) = self
            .let_in(&visitor.sock, &head, caller, typed.as_deref())
            .ok_or(Said::Closed)?;
        // From here on they are no stranger, and take no stranger's place.
        drop(place);
        if typed.is_some() {
            let word = address.key.word(&address.name, now() + COOKIE_LASTS);
            let to = came_from(&head, &address.name);
            return Err(Said::In { word, to });
        }
        let person = person(&head);
        let why = |why| Said::Why(why, person);
        let place = Slot::take(&self.places.guests, GUESTS);
        let _place = place.ok_or_else(|| why(Why::Full))?;
        if let Some(not) = app.not {
            return Err(why(Why::Off {
                app: app.name,
                why: not,
            }));
        }
        let to = (self.ways.app)(&app.at).map_err(|e| {
            tracing::info!(app = %app.id, error = %e, "front: the app does not answer");
            why(Why::Silent(app.name.clone()))
        })?;
        guest.holds(&to).map_err(|_| Said::Closed)?;
        let from = decide::from_afar(&head).ok_or(Said::Closed)?;
        let last = Last {
            from: from.to_string(),
            mark: None,
            public: true,
        };
        self.carried(visitor, head, body, to, Some(&last), app.name)
            .map_err(why)
    }

    /// The app this request may have. One look at what is open answers it and
    /// writes the visit down, so none slips past a `cut`.
    fn let_in(
        &self,
        visitor: &Sock,
        head: &Head,
        caller: Option<&Peer>,
        typed: Option<&str>,
    ) -> Option<(App, Address, LetIn<'_>)> {
        let allowed = (self.ways.tunnel)();
        let end = visitor.try_clone().ok()?;
        let asked = head.one("host")?;
        let mut now = self.now.lock_ok();
        // The apps of this computer alone: never the home's pages, its models
        // or what another computer has.
        let named = |a: &&App| (a.public.as_deref()).is_some_and(|n| n.eq_ignore_ascii_case(asked));
        let app = now.here.iter().find(named)?.clone();
        let address = now.address(&app)?.clone();
        let from = From::Tunnel {
            caller,
            allowed: &allowed,
            address: &address,
            typed,
        };
        let name = Named::Public {
            name: &address.name,
        };
        decide::decide(&from, app.who, false, head, name).ok()?;
        now.guest += 1;
        let number = now.guest;
        now.guests.push(Guest {
            number,
            app: app.id.clone(),
            ends: vec![end],
        });
        Some((app, address, LetIn(self, number)))
    }
}

/// The key in the form of our page, all of it within the time of a head.
fn typed(visitor: &mut Reader, body: Body) -> Option<String> {
    let until = Deadline::after(HEAD);
    let mut form = Vec::new();
    let read = visitor.each(body, &mut |part| {
        form.extend_from_slice(part);
        match form.len() > FORM || until.passed() {
            true => Err(ErrorKind::InvalidData.into()),
            false => Ok(()),
        }
    });
    read.ok()?;
    let form = String::from_utf8(form).ok()?;
    let key = form.split('&').find_map(|f| f.strip_prefix("key="))?;
    // A space pasted with it, and a phone that begins with a capital.
    Some(key.replace("%20", "").replace('+', "").to_ascii_lowercase())
}

/// The page of this very name that our own was shown in place of.
fn came_from(head: &Head, name: &str) -> String {
    let own = format!("https://{name}");
    let path = head.one("referer").and_then(|r| r.strip_prefix(&own));
    let path = path
        .filter(|p| p.starts_with('/') && *p != TYPED && p.bytes().all(|b| b.is_ascii_graphic()));
    format!("{own}{}", path.unwrap_or("/"))
}

fn went_in(word: &str, to: &str) -> String {
    format!(
        "HTTP/1.1 303 See Other\r\nLocation: {to}\r\n\
         Set-Cookie: {COOKIE}={word}; Path=/; Max-Age={COOKIE_LASTS}; Secure; HttpOnly; SameSite=Lax\r\n\
         Content-Length: 0\r\nCache-Control: no-store\r\n{NOT_KEPT}: no-store\r\nConnection: close\r\n\r\n"
    )
}

/// The same for everybody who is refused.
fn closed() -> String {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\"><meta name=\"robots\" content=\"noindex\">\
         <title>This app is closed</title><style>{STYLE}</style></head>\
         <body><main><h1>This app is closed</h1><p>Type its key. If this page comes back, the key was not right.</p>\
         <form method=\"post\" action=\"{TYPED}\"><input name=\"key\" type=\"password\" aria-label=\"Key\" \
         autocomplete=\"current-password\" autocapitalize=\"none\" required autofocus>\
         <button>Open</button></form></main></body></html>"
    );
    format!(
        "HTTP/1.1 403 Forbidden\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\n{NOT_KEPT}: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: same-origin\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(headers: &[(&str, &str)]) -> Head {
        let headers = headers.iter();
        Head {
            first: ["GET", "/", "HTTP/1.1"].map(Into::into),
            headers: headers.map(|(n, v)| ((*n).into(), (*v).into())).collect(),
        }
    }

    fn address(name: &str) -> Address {
        Address {
            name: name.into(),
            open: true,
            key: Key::make(),
        }
    }

    #[test]
    fn a_key_is_160_random_bits_and_is_never_printed() {
        let (a, b) = (Key::make(), Key::make());
        assert_ne!(a, b);
        assert!(
            a.0.len() == 32
                && a.0
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        );
        let whole = address("photos.example.org");
        assert!(!format!("{whole:?} {a:?}").contains(&whole.key.0));
    }

    #[test]
    fn a_cookie_is_good_for_its_key_its_name_and_thirty_days() {
        let photos = address("photos.example.org");
        let word = photos.key.word(&photos.name, 1000);
        assert!(!word.contains(&photos.key.0));
        let brings = |a: &Address, word: &str, now| {
            let all = format!("a=1; {COOKIE}={word}; b=2");
            a.opens_at(&asks(&[("Cookie", &all)]), None, now)
        };
        assert!(brings(&photos, &word, 999));
        assert!(!brings(&photos, &word, 1000), "it is over");
        // Made longer by whoever holds it.
        let longer = word.replacen("1000", "9000", 1);
        assert!(!brings(&photos, &longer, 999));
        // Of another app, and of this one under another key or name.
        assert!(!brings(&address("photos.example.org"), &word, 999));
        let moved = Address {
            name: "notes.example.org".into(),
            ..photos.clone()
        };
        assert!(!brings(&moved, &word, 999));
        for no in ["", ".", "1000", "1000.", &photos.key.0] {
            assert!(!brings(&photos, no, 999), "{no}");
        }
    }

    #[test]
    fn a_key_said_twice_or_in_part_is_none() {
        let a = address("photos.example.org");
        let key = a.key.0.as_str();
        assert!(a.opens(&asks(&[("X-Door-Key", key)]), None));
        assert!(a.opens(&asks(&[]), Some(key)));
        assert!(!a.opens(&asks(&[("X-Door-Key", key), ("x-door-key", "x")]), None));
        for no in ["", &key[..31], &format!("{key}a"), &format!("{key},{key}")] {
            assert!(!a.opens(&asks(&[("X-Door-Key", no)]), Some(no)), "{no}");
        }
        let shut = Address {
            open: false,
            ..a.clone()
        };
        assert!(!shut.opens(&asks(&[("X-Door-Key", key)]), Some(key)));
    }

    #[test]
    fn whoever_typed_the_key_goes_on_at_this_name_alone() {
        let to = |referer: &str| came_from(&asks(&[("Referer", referer)]), "photos.example.org");
        let own = "https://photos.example.org";
        assert_eq!(to(&format!("{own}/album?a=1")), format!("{own}/album?a=1"));
        for no in [
            "",
            "https://evil.example/x",
            "https://photos.example.org.evil.example/",
            "https://photos.example.org@evil.example/",
            "https://photos.example.org/.door",
        ] {
            assert_eq!(to(no), format!("{own}/"), "{no}");
        }
    }
}
