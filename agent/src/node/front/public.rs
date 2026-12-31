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
//! **Only over https.** Cloudflare says how a visitor came to it. One who came
//! over plain http is sent to https and gets nothing else: no page to type a key
//! on, no word of the app, and a key or cookie they brought does not count. A
//! browser that was here once goes to https by itself. What a program sends to an
//! `http://` address by itself is sent before anybody can say no: `IN_CLEAR`.
//!
//! **The places here are counted apart** from those of the home's own visits,
//! and those of strangers from those of whoever brought the key. No visitor has
//! all of those for the forms of our page, and no app all of those for guests.
//!
//! **What was let in ends** with its reason: the app gone, no longer `keyed` or
//! under another name, the address closed, another key, the front stopped.
//! `Now::ask_again` says which, after every change of one of them.
//!
//! **An address goes with its app.** When the plan no longer opens the app under
//! that name, its key is forgotten here (`Front::named`): put back, it is closed.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, ErrorKind, Write};
use std::net::{IpAddr, Ipv6Addr, Shutdown};
use std::sync::atomic::AtomicUsize;
use std::sync::Mutex;

use daedalus_plan::document::Who;

use hmac::{Hmac, Mac};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use super::carry::Last;
use super::decide::{self, From, Named};
use super::http::{Body, Head, Reader};
use super::page::{person, NOT_KEPT, STYLE};
use super::{leave, App, Front, Now, Slot, Why, HEAD};
use crate::ipc::door::{peer_allowed, Allowed, Peer};
use crate::net::Sock;
use crate::util::LockExt;

/// Where the tunnel's program finds the front, below the data folder.
pub const SOCKET: &str = "run/tunnel.sock";

/// What a program sends the key in.
pub const HEADER: &str = "x-door-key";
/// `__Host-`: a browser takes it from this very name alone, never from
/// another one under the same domain.
pub const COOKIE: &str = "__Host-door-key";
const COOKIE_LASTS: u64 = 30 * 24 * 60 * 60;
/// What a browser keeps for a year: this very name over https alone. Never its
/// neighbours, which are not ours.
pub const HSTS: &str = "max-age=31536000";
/// Beside the address, wherever it is shown.
pub const IN_CLEAR: &str = "Give an app on your phone the whole address, with https:// in front. With http:// it would send the key where others on the way can read it.";
/// Where our page sends what was typed. The one path of an app that is ours,
/// written in this one way.
const TYPED: &str = "/.door";
/// The longest form with a key in it.
const FORM: u64 = 1024;
/// Our cookie is not looked for in more of them than this, all together.
const COOKIES: usize = 16 << 10;

/// Visits at once whose request is not read yet: a moment for each.
pub(super) const KNOCKING: usize = 128;
/// Refused ones that are still sending.
pub(super) const SENDING: usize = 16;
/// Forms on their way: to names that are open, as many to names that are not,
/// and of one visitor.
pub(super) const FORMS: usize = 64;
pub(super) const FORMS_EACH: usize = 4;
/// Visits that brought a key: in all, and to one app. A browser asks for a
/// hundred things at once here, where at home it asks for six.
pub(super) const GUESTS: usize = 256;
pub(super) const GUESTS_EACH: usize = 128;

#[derive(Default)]
pub(super) struct Places {
    pub knocking: AtomicUsize,
    pub sending: AtomicUsize,
    /// By whether the name is open, and by visitor.
    pub forms: Mutex<BTreeMap<(bool, IpAddr), usize>>,
}

/// The place of a form on its way, given back when dropped.
struct Form<'a>(&'a Places, (bool, IpAddr));
impl<'a> Form<'a> {
    /// A name that is not open has places too, of its own: refused before the
    /// form is read, it would be known by that.
    fn take(places: &'a Places, open: bool, from: IpAddr) -> Option<Self> {
        let from = visitor(from);
        let mut all = places.forms.lock_ok();
        let of = |it: &dyn Fn(&(bool, IpAddr)) -> bool| -> usize {
            all.iter().filter(|(k, _)| it(k)).map(|(_, n)| n).sum()
        };
        if of(&|k| k.1 == from) >= FORMS_EACH || of(&|k| k.0 == open) >= FORMS {
            return None;
        }
        *all.entry((open, from)).or_default() += 1;
        drop(all);
        Some(Self(places, (open, from)))
    }
}
impl Drop for Form<'_> {
    fn drop(&mut self) {
        let mut all = self.0.forms.lock_ok();
        if let Some(n) = all.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                all.remove(&self.1);
            }
        }
    }
}

/// Whose an address is: of IPv6 a home has 2^64, told apart by nothing.
fn visitor(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).into(),
        ip => ip,
    }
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
    /// Whether this request opens it: with the key in its header, or with our
    /// cookie. One that types a key is asked for that alone: a cookie would
    /// make itself last for ever.
    pub fn opens(&self, head: &Head, typed: Option<&str>) -> bool {
        self.opens_at(head, typed, now(crate::time::now_unix()))
    }

    fn opens_at(&self, head: &Head, typed: Option<&str>, now: u64) -> bool {
        if !self.open {
            return false;
        }
        if let Some(key) = typed {
            return self.key.is(key);
        }
        head.one(HEADER).is_some_and(|k| self.key.is(k))
            || our_word(head).is_some_and(|w| self.key.is_word(w, &self.name, now))
    }
}

/// What our cookie says. A browser has one: each more would cost a sum.
fn our_word(head: &Head) -> Option<&str> {
    if head.all("cookie").map(<[u8]>::len).sum::<usize>() > COOKIES {
        return None;
    }
    let mut ours = (head.all("cookie"))
        .flat_map(|v| v.split(|b| *b == b';'))
        .filter_map(|c| std::str::from_utf8(c.trim_ascii()).ok()?.split_once('='))
        .filter(|(name, _)| *name == COOKIE);
    let (_, word) = ours.next()?;
    ours.next().is_none().then_some(word)
}

/// The time a cookie is held against: a computer that does not know it takes
/// none.
fn now(clock: Option<u64>) -> u64 {
    clock.unwrap_or(u64::MAX)
}

/// A visit that was let in: for what, and its two ends once it has them.
pub(super) struct Guest {
    number: u64,
    app: String,
    address: Address,
    ends: Vec<Sock>,
}

impl Now {
    /// This app's address, while it is open: the plan and this computer agree
    /// on it, and the front goes on.
    fn address(&self, app: &App) -> Option<&Address> {
        let kept = self.kept.public.get(&app.id)?;
        let agreed = app.who == Who::Keyed && app.public.as_ref() == Some(&kept.name);
        (agreed && kept.open && !self.stopped).then_some(kept)
    }

    /// Whether `app` is open under this very address and key.
    fn still(&self, app: &str, address: &Address) -> bool {
        let app = self.here.iter().find(|a| a.id == app);
        app.and_then(|a| self.address(a)) == Some(address)
    }

    /// Whether anything here is open to the internet.
    #[cfg(unix)]
    pub(super) fn any_address(&self) -> bool {
        self.here.iter().any(|a| self.address(a).is_some())
    }

    /// Every visit from the internet whose reason is gone ends. Asked after
    /// each change of what is open.
    pub(super) fn ask_again(&mut self) {
        let mut all = std::mem::take(&mut self.guests);
        all.retain(|g| {
            let stays = self.still(&g.app, &g.address);
            if !stays {
                g.ends
                    .iter()
                    .for_each(|end| drop(end.shutdown(Shutdown::Both)));
            }
            stays
        });
        self.guests = all;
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
    /// They came over plain http: the same address over https.
    Forward(String),
    /// The key was typed: the cookie, and where to go on.
    In { word: String, to: String },
    /// They brought the key, and the app is not to be had.
    Why(Why, bool),
}

impl Front {
    /// Opens this app's address to whoever brings its key, and says the key:
    /// the one it had, or a new one.
    pub fn open_address(&self, app: &str) -> Result<String, String> {
        let not = "it was not opened, because that could not be kept";
        self.change(app, not, |name, had| Address {
            name,
            open: true,
            key: had.map_or_else(Key::make, |a| a.key.clone()),
        })
    }

    /// Another key: the old one, every cookie and every visit made with it are
    /// over. What was closed stays closed. An error says that all is as before.
    pub fn new_key(&self, app: &str) -> Result<String, String> {
        let not = "there is no new key, because it could not be kept: the old key still works, and whoever is in stays. Close the address to end that";
        self.change(app, not, |name, had| Address {
            open: had.is_some_and(|a| a.open && a.name == name),
            name,
            key: Key::make(),
        })
    }

    /// The key again, for the owner's next phone.
    pub fn key(&self, app: &str) -> Option<String> {
        let now = self.now.lock_ok();
        now.kept.public.get(app).map(|a| a.key.0.clone())
    }

    /// This app's address, as it is shown and copied: always with https.
    pub fn address(&self, app: &str) -> Option<String> {
        let now = self.now.lock_ok();
        let kept = now.kept.public.get(app)?;
        Some(format!("https://{}", kept.name))
    }

    /// Nobody comes in from the internet from now on, and whoever is in goes.
    /// An error says that it is closed, and until when: it is kept as soon as
    /// that is possible again (`keep_what_waits`).
    pub fn close_address(&self, app: &str) -> Result<(), String> {
        let mut now = self.now.lock_ok();
        if let Some(address) = now.kept.public.get_mut(app) {
            address.open = false;
        }
        now.ask_again();
        self.keep(&mut now).map_err(|e| {
            format!("it is closed, but that could not be kept yet: if Daedalus starts again before it is, the address opens again ({e})")
        })
    }

    /// The names under which the plan opens apps to a key, by app, once that
    /// plan stands. Every other address is forgotten, and its key.
    pub fn named(&self, names: &BTreeMap<String, String>) {
        let mut now = self.now.lock_ok();
        let had = now.kept.public.len();
        let stays = |app: &String, a: &mut Address| names.get(app) == Some(&a.name);
        now.kept.public.retain(stays);
        if now.kept.public.len() != had {
            now.ask_again();
            // One that fails is tried again.
            let _ = self.keep(&mut now);
        }
    }

    /// Nobody comes in from the internet any more, and whoever is in goes.
    pub(super) fn stop(&self) {
        let mut now = self.now.lock_ok();
        now.stopped = true;
        now.ask_again();
    }

    /// Kept before it counts. `not`: what to say when it cannot be.
    fn change(
        &self,
        app: &str,
        not: &str,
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
        self.write(&kept).map_err(|e| format!("{not} ({e})"))?;
        (now.kept, now.waits) = (kept, false);
        now.ask_again();
        Ok(key)
    }

    /// One connection on the tunnel's socket, to its end. `caller`: whose the
    /// other end is, as the system says.
    pub fn tunnel(&self, sock: Sock, caller: Option<&Peer>) {
        let Ok(mut back) = sock.try_clone() else {
            return;
        };
        let allowed = (self.ways.tunnel)();
        // Another account of this computer takes nobody's place.
        if !peer_allowed(caller, &allowed) {
            let _ = back.shutdown(Shutdown::Both);
            return;
        }
        let _ = back.set_write_timeout(Some(HEAD));
        let mut sends = false;
        let sent = match self.knock(sock, caller, &allowed, &mut sends) {
            Ok(()) | Err(Said::Nothing) => return,
            Err(Said::Closed) => back.write_all(closed().as_bytes()),
            Err(Said::Forward(to)) => back.write_all(forward(&to).as_bytes()),
            Err(Said::In { word, to }) => back.write_all(went_in(&word, &to).as_bytes()),
            Err(Said::Why(why, person)) => {
                let hsts = format!("Strict-Transport-Security: {HSTS}\r\n");
                why.send_with(person, &hsts, &mut back)
            }
        };
        let slot = (sends && sent.is_ok()).then(|| Slot::take(&self.places.sending, SENDING));
        // Held until they were heard out.
        if let Some(_slot) = slot.flatten() {
            leave(&mut back);
        }
        let _ = back.shutdown(Shutdown::Both);
    }

    /// `sends`: they may still be sending what nobody reads.
    fn knock(
        &self,
        sock: Sock,
        caller: Option<&Peer>,
        allowed: &Allowed,
        sends: &mut bool,
    ) -> Result<(), Said> {
        let place = Slot::take(&self.places.knocking, KNOCKING);
        let mut place = Some(place.ok_or(Said::Closed)?);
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
        // Of every name alike, so nothing is learnt by it.
        if !decide::over_https(&head) {
            return Err(over_there(&head).map_or(Said::Nothing, Said::Forward));
        }
        let typed = if head.first[0] == "POST" && head.first[1] == TYPED {
            let Body::Sized(size @ ..=FORM) = body else {
                return Err(Said::Closed);
            };
            let from = decide::from_afar(&head).ok_or(Said::Closed)?;
            let open = self.asked(&head).is_some();
            let _form = Form::take(&self.places, open, from).ok_or(Said::Closed)?;
            // A slow form has its own, and keeps out no request.
            place = None;
            let form = visitor.whole(size as usize, HEAD);
            let form = form.map_err(|_| Said::Closed)?;
            // All of it was read.
            *sends = false;
            Some(typed(form).ok_or(Said::Closed)?)
        } else {
            None
        };

        let (app, address, guest) =
            self.let_in(&visitor.sock, &head, caller, allowed, typed.as_deref())?;
        // From here on they are no stranger, and take no stranger's place.
        drop(place);
        if typed.is_some() {
            // Without a clock, one that is over as soon as there is one.
            let made = crate::time::now_unix().unwrap_or(0);
            let word = address.key.word(&address.name, made + COOKIE_LASTS);
            let to = came_from(&head, &address.name);
            return Err(Said::In { word, to });
        }
        let person = person(&head);
        let why = |why| Said::Why(why, person);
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

    /// The app whose open address this request names. The apps of this computer
    /// alone: never the home's pages, its models or what another computer has.
    pub(super) fn asked(&self, head: &Head) -> Option<(App, Address)> {
        let asked = head.one("host")?;
        let now = self.now.lock_ok();
        let named = |a: &&App| (a.public.as_deref()).is_some_and(|n| n.eq_ignore_ascii_case(asked));
        let app = now.here.iter().find(named)?;
        Some((app.clone(), now.address(app)?.clone()))
    }

    /// The app this request may have, with the visit written down. The key is
    /// held against it while nothing is locked.
    fn let_in(
        &self,
        visitor: &Sock,
        head: &Head,
        caller: Option<&Peer>,
        allowed: &Allowed,
        typed: Option<&str>,
    ) -> Result<(App, Address, LetIn<'_>), Said> {
        let (app, address) = self.asked(head).ok_or(Said::Closed)?;
        let from = From::Tunnel {
            caller,
            allowed,
            address: &address,
            typed,
        };
        let name = Named::Public {
            name: &address.name,
        };
        decide::decide(&from, app.who, false, head, name).map_err(|_| Said::Closed)?;
        let guest = self.write_down(visitor, &app, &address)?;
        // Our page alone is to be had without a place.
        match guest {
            (_, true) if typed.is_none() => Err(Said::Why(Why::Full, person(head))),
            (guest, _) => Ok((app, address, guest)),
        }
    }

    /// A visit that brought this address's key, and whether there was no place
    /// for it. Whether it is still the app's address is asked with the writing,
    /// so no visit slips past `ask_again`.
    fn write_down(
        &self,
        visitor: &Sock,
        app: &App,
        address: &Address,
    ) -> Result<(LetIn<'_>, bool), Said> {
        let end = visitor.try_clone().map_err(|_| Said::Closed)?;
        let mut now = self.now.lock_ok();
        if !now.still(&app.id, address) {
            return Err(Said::Closed);
        }
        let of_the_app = now.guests.iter().filter(|g| g.app == app.id).count();
        let full = of_the_app >= GUESTS_EACH || now.guests.len() >= GUESTS;
        now.guest += 1;
        let number = now.guest;
        now.guests.push(Guest {
            number,
            app: app.id.clone(),
            address: address.clone(),
            ends: vec![end],
        });
        Ok((LetIn(self, number), full))
    }
}

/// The key in the form of our page.
fn typed(form: Vec<u8>) -> Option<String> {
    let form = String::from_utf8(form).ok()?;
    let key = form.split('&').find_map(|f| f.strip_prefix("key="))?;
    // A space pasted with it, and a phone that begins with a capital.
    Some(key.replace("%20", "").replace('+', "").to_ascii_lowercase())
}

/// The same address over https, for a name that can be one.
fn over_there(head: &Head) -> Option<String> {
    let name = head.one("host")?;
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    let path = match head.first[1].as_str() {
        TYPED => "/",
        path if path.starts_with('/') => path,
        _ => "/",
    };
    (!name.is_empty() && name.bytes().all(plain)).then(|| format!("https://{name}{path}"))
}

/// 301: a form becomes a plain question, and what was typed is not sent on.
fn forward(to: &str) -> String {
    format!(
        "HTTP/1.1 301 Moved Permanently\r\nLocation: {to}\r\nContent-Length: 0\r\n\
         Cache-Control: no-store\r\n{NOT_KEPT}: no-store\r\nConnection: close\r\n\r\n"
    )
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
         Strict-Transport-Security: {HSTS}\r\n\
         Content-Length: 0\r\nCache-Control: no-store\r\n{NOT_KEPT}: no-store\r\nConnection: close\r\n\r\n"
    )
}

/// The same for everybody who is refused. What could not be read may have come
/// over plain http: its form goes to https all the same (`upgrade-…`).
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
         Referrer-Policy: same-origin\r\nStrict-Transport-Security: {HSTS}\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; upgrade-insecure-requests\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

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

    /// 32 places, and at each of them any of 32 letters: five bits, all of them
    /// used. One that never comes in 1,000 keys does so once in 10^13 tries.
    #[test]
    fn a_key_is_160_random_bits_and_is_never_printed() {
        let keys: Vec<Key> = (0..1000).map(|_| Key::make()).collect();
        assert!(keys.iter().all(|k| k.0.len() == 32));
        for at in 0..32 {
            let letters: BTreeSet<u8> = keys.iter().map(|k| k.0.as_bytes()[at]).collect();
            assert_eq!(letters.len(), 32, "at {at}");
            let plain = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
            assert!(letters.iter().all(plain));
        }
        let (a, b) = (&keys[0], &keys[1]);
        assert_ne!(a, b);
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
        // A computer without a clock, and one with.
        assert!(brings(&photos, &word, now(Some(999))));
        assert!(!brings(&photos, &word, now(None)));
    }

    /// The key was right, and the address changes before the visit is written.
    #[test]
    fn closed_while_the_key_is_looked_at_lets_nobody_in() {
        use super::super::tests::{app, front, installed, pair};
        let dir = std::env::temp_dir().join(crate::util::mint_id());
        std::fs::create_dir_all(&dir).unwrap();
        let name = "photos.example.org";
        let photos = App {
            who: Who::Keyed,
            public: Some(name.into()),
            ..installed("photos", &app("photos"))
        };
        let f = front(None, vec![photos]);
        f.open(dir.join("front.json"));
        let (visitor, _there) = pair();
        let visitor = Sock::Tcp(visitor);
        for ends in [Front::close_address, |f: &Front, a: &str| {
            f.new_key(a).map(drop)
        }] {
            f.open_address("photos").unwrap();
            let (app, address) = f.asked(&asks(&[("Host", name)])).unwrap();
            assert!(f.write_down(&visitor, &app, &address).is_ok());
            ends(&f, "photos").unwrap();
            assert!(f.write_down(&visitor, &app, &address).is_err());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn our_cookie_is_there_once_and_among_few() {
        let a = address("photos.example.org");
        let ours = format!("{COOKIE}={}", a.key.word(&a.name, 1000));
        let brings = |cookies: &[&str]| {
            let all: Vec<_> = cookies.iter().map(|c| ("Cookie", *c)).collect();
            a.opens_at(&asks(&all), None, 999)
        };
        assert!(brings(&[&ours]) && brings(&["a=1", &ours]));
        assert!(!brings(&[&format!("{ours}; {ours}")]));
        assert!(!brings(&[&ours, &ours]));
        assert!(!brings(&[&format!("{COOKIE}=1; {ours}")]));
        let app_s = "x".repeat(COOKIES - ours.len());
        assert!(brings(&[&ours, &app_s]));
        assert!(!brings(&[&ours, &app_s, "x"]));
    }

    #[test]
    fn a_cookie_does_not_stand_in_for_a_key_that_was_typed() {
        let a = address("photos.example.org");
        let cookie = format!("{COOKIE}={}", a.key.word(&a.name, 1000));
        let head = asks(&[("Cookie", &cookie), ("X-Door-Key", &a.key.0)]);
        assert!(a.opens_at(&head, None, 999));
        assert!(!a.opens_at(&head, Some("wrong"), 999));
    }

    #[test]
    fn a_visitor_has_a_few_forms_and_a_name_that_is_not_open_its_own() {
        let places = Places::default();
        let ip = |n: u32| IpAddr::from(n.to_be_bytes());
        let take = |open, ip| Form::take(&places, open, ip);
        let one: Vec<_> = (0..FORMS_EACH)
            .map(|_| take(true, ip(1)).unwrap())
            .collect();
        // Nor under another name.
        assert!(take(true, ip(1)).is_none() && take(false, ip(1)).is_none());
        let others = FORMS - FORMS_EACH;
        let all: Vec<_> = (0..others)
            .map(|n| take(true, ip(2 + n as u32)).unwrap())
            .collect();
        assert!(take(true, ip(1000)).is_none());
        let strangers: Vec<_> = (0..FORMS)
            .map(|n| take(false, ip(2000 + n as u32)).unwrap())
            .collect();
        assert!(take(false, ip(1000)).is_none());
        drop(one);
        assert!(take(true, ip(1)).is_some());
        drop((all, strangers));
        assert!(places.forms.lock_ok().is_empty());
        // A home has many addresses of IPv6, and one of its visitors all of them.
        let six = |t: &str| t.parse::<IpAddr>().unwrap();
        let _one: Vec<_> = (0..FORMS_EACH)
            .map(|n| take(true, six(&format!("2001:db8:0:1::{n}"))).unwrap())
            .collect();
        assert!(take(true, six("2001:db8:0:1:ffff::1")).is_none());
        assert!(take(true, six("2001:db8:0:2::1")).is_some());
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
