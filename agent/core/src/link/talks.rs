//! The link over a line of today (net/SPEC.md, The link): every message a talk
//! of its own, with no encryption and no lines beside the line's own. Whoever
//! has the link sends and hears the same JSON as over TCP (wire.rs); only here
//! is it known that a request and its answer share a stream and need no `id`.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::conn::Conn;
use super::tls::{Client, ConnectError, Meter, Recv};
use super::{wire, HANDSHAKE_TIMEOUT, TICK, WRITE_TIMEOUT};
use crate::identity::digest;
use crate::ipc::MAX_LINE;
use crate::net::line::{About, Asked, Held, No, NoTalk, Stream};
use crate::net::Sock;
use crate::util::LockExt;

/// The name of the talk.
pub const LINK: &str = "link";
/// The links on one line at once: a computer has one, and for a moment the one
/// before it.
const LINKS: usize = 4;
/// The last message of either side.
const BYE: &str = r#"{"e":"bye"}"#;
/// How long the answers that are on their way are waited for after it.
const LAST: Duration = Duration::from_secs(1);

/// A message as it is written: a request, an event or an answer. `id` is for
/// this computer alone.
#[derive(Default, Serialize, Deserialize)]
struct Message<'a> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    m: Option<&'a RawValue>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    e: Option<&'a RawValue>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    p: Option<&'a RawValue>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    ok: Option<&'a RawValue>,
    #[serde(borrow, default, skip_serializing_if = "Option::is_none")]
    err: Option<&'a RawValue>,
}
impl<'a> Message<'a> {
    fn read(text: &'a [u8]) -> io::Result<Self> {
        Ok(serde_json::from_slice(text)?)
    }
    fn with(self, id: Option<u64>) -> io::Result<Vec<u8>> {
        Ok(serde_json::to_vec(&Self { id, ..self })?)
    }
}

/// What the other side says on one line, sorted by link. Clones are the same.
#[derive(Clone, Default)]
pub struct Links(Arc<Mutex<HashMap<String, mpsc::Sender<Came>>>>);

enum Came {
    /// The other side's message of this number.
    Asked(u64, Box<Asked>),
    /// The answer to a request of ours, or to what needed none.
    Answered(Option<u64>, Result<Vec<u8>, NoTalk>),
}

/// The link and the number of a message in it.
fn numbered(to: &str) -> Option<(&str, u64)> {
    let (link, number) = to.split_once('/')?;
    let drawn = link.len() == 16 && link.bytes().all(|c| c.is_ascii_hexdigit());
    Some((link, number.parse().ok()?)).filter(|_| drawn)
}

impl Links {
    /// A link this computer begins.
    pub fn begin(&self, held: &Held) -> Talks {
        let mut drawn = [0; 8];
        OsRng.fill_bytes(&mut drawn);
        let (link, (tell, inbox)) = (hex::encode(drawn), mpsc::channel());
        self.0.lock_ok().insert(link.clone(), tell.clone());
        Talks::new(self.clone(), held.clone(), link, (tell, inbox), false)
    }

    /// Where a message of the other side goes. A link it began with it comes
    /// back; only a home lets `begin`.
    pub fn take(&self, asked: Asked, begin: bool) -> Option<Talks> {
        let to = asked.about.to.clone().unwrap_or_default();
        let Some((link, number)) = numbered(&to) else {
            asked.no(No::NotHere, "");
            return None;
        };
        let mut links = self.0.lock_ok();
        let (no, asked) = if let Some(tell) = links.get(link) {
            match tell.send(Came::Asked(number, Box::new(asked))) {
                Err(mpsc::SendError(Came::Asked(_, asked))) => (No::NotHere, *asked),
                _ => return None,
            }
        } else if !begin || number != 0 {
            (No::NotHere, asked)
        } else if links.len() >= LINKS {
            (No::Busy, asked)
        } else {
            let (held, (tell, inbox)) = (asked.held().clone(), mpsc::channel());
            let _ = tell.send(Came::Asked(0, Box::new(asked)));
            links.insert(link.into(), tell.clone());
            drop(links);
            let both = (tell, inbox);
            return Some(Talks::new(self.clone(), held, link.into(), both, true));
        };
        drop(links);
        asked.no(no, "");
        None
    }
}

/// One link, for the thread that has it.
pub struct Talks {
    links: Links,
    held: Held,
    link: String,
    /// The messages said here.
    said: u64,
    tell: mpsc::Sender<Came>,
    inbox: mpsc::Receiver<Came>,
    /// Messages of the other side that wait for their turn, and whose it is.
    /// They are 64 at most: each has a stream of its own (net/line/held.rs).
    came: BTreeMap<u64, Asked>,
    next: u64,
    /// The one being read.
    reading: Option<(Stream, Vec<u8>)>,
    /// Whether the other side may be read: a home may, the computer that began
    /// the link once its first message was answered. What a home says next can
    /// be here sooner.
    greeted: bool,
    /// The requests of the other side that wait for an answer from here, by
    /// the number they were given here.
    replies: HashMap<u64, Stream>,
    given: u64,
    /// Requests of ours without an answer.
    open: usize,
    /// Messages of ours the other side did not take yet.
    unheard: Arc<(Mutex<usize>, Condvar)>,
    /// When the other side said that it is over.
    over: Option<Instant>,
    closed: bool,
    max: usize,
    meter: Option<Arc<dyn Meter>>,
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

impl Talks {
    fn new(
        links: Links,
        held: Held,
        link: String,
        (tell, inbox): (mpsc::Sender<Came>, mpsc::Receiver<Came>),
        greeted: bool,
    ) -> Self {
        Self {
            links,
            held,
            link,
            said: 0,
            tell,
            inbox,
            came: BTreeMap::new(),
            next: 0,
            reading: None,
            greeted,
            replies: HashMap::new(),
            given: 0,
            open: 0,
            unheard: Arc::default(),
            over: None,
            closed: false,
            max: MAX_LINE,
            meter: None,
        }
    }

    pub fn held(&self) -> &Held {
        &self.held
    }
    pub fn set_max_line(&mut self, n: usize) {
        self.max = n.min(MAX_LINE);
    }
    pub fn set_meter(&mut self, meter: Arc<dyn Meter>) {
        self.meter = Some(meter);
    }

    /// One message, as over TCP. A heartbeat is none: the line has its own.
    pub fn send(&mut self, line: &str) -> io::Result<()> {
        if line == wire::HB_LINE {
            return Ok(());
        }
        if line.len() > MAX_LINE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if self.closed || self.over.is_some() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let message = Message::read(line.as_bytes())?;
        let id = message.id;
        if message.m.is_some() || message.e.is_some() {
            let id = id.filter(|_| message.m.is_some());
            self.tell(id, &message.with(None)?)?;
        } else if let Some(mut reply) = id.and_then(|id| self.replies.remove(&id)) {
            reply.write_all(&message.with(None)?)?;
            reply.shutdown(Shutdown::Write)?;
        }
        if let Some(meter) = &self.meter {
            meter.sent(line.as_bytes());
        }
        Ok(())
    }

    fn tell(&mut self, request: Option<u64>, body: &[u8]) -> io::Result<()> {
        let about = About {
            to: Some(format!("{}/{}", self.link, self.said)),
            ..LINK.into()
        };
        let (tell, unheard) = (self.tell.clone(), self.unheard.clone());
        *unheard.0.lock_ok() += 1;
        let heard = move |answer| {
            let _ = tell.send(Came::Answered(request, answer));
            *unheard.0.lock_ok() -= 1;
            unheard.1.notify_all();
        };
        let held = &self.held;
        if let Err(e) = held.tell(&about, body, MAX_LINE, WRITE_TIMEOUT, heard) {
            *self.unheard.0.lock_ok() -= 1;
            return Err(e);
        }
        self.said += 1;
        self.open += usize::from(request.is_some());
        Ok(())
    }

    /// The next message, or `Idle` after a `TICK`.
    pub fn recv(&mut self) -> io::Result<Recv> {
        let until = Instant::now() + TICK;
        loop {
            if self.reading.is_some() {
                match self.read(until)? {
                    Some(text) => match self.message(text)? {
                        Some(line) => return Ok(self.got(line)),
                        None => continue,
                    },
                    None => return Ok(Recv::Idle),
                }
            }
            if self.greeted && self.over.is_none() {
                if let Some(asked) = self.came.remove(&self.next) {
                    self.next += 1;
                    self.reading = Some((asked.yes()?, vec![]));
                    continue;
                }
            }
            if self
                .over
                .is_some_and(|at| self.open == 0 || at.elapsed() > LAST)
            {
                return Ok(Recv::Closed);
            }
            let left = until.saturating_duration_since(Instant::now());
            match self.inbox.recv_timeout(left) {
                Ok(Came::Asked(number, asked)) => {
                    if number < self.next || self.came.insert(number, *asked).is_some() {
                        return Err(invalid("one number twice"));
                    }
                }
                Ok(Came::Answered(request, answer)) => {
                    self.open -= usize::from(request.is_some());
                    match (request, answer) {
                        (_, Err(_)) => {
                            self.over.get_or_insert_with(Instant::now);
                        }
                        (Some(id), Ok(text)) => {
                            self.greeted = true;
                            let Message { ok, err, .. } = Message::read(&text)?;
                            let answer = Message {
                                ok,
                                err,
                                ..Message::default()
                            };
                            return Ok(self.got(answer.with(Some(id))?));
                        }
                        (None, Ok(_)) => {}
                    }
                }
                Err(_) if self.held.ended() => return Ok(Recv::Closed),
                Err(_) => return Ok(Recv::Idle),
            }
        }
    }

    fn got(&self, line: Vec<u8>) -> Recv {
        if let Some(meter) = &self.meter {
            meter.received(&line);
        }
        Recv::Line(line)
    }

    /// Goes on with the message being read; None: there is more to come.
    fn read(&mut self, until: Instant) -> io::Result<Option<Vec<u8>>> {
        let Some((stream, text)) = &mut self.reading else {
            return Ok(None);
        };
        let mut part = vec![0; 16 * 1024];
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            stream.set_read_timeout(Some(left))?;
            match stream.read(&mut part) {
                Ok(0) => return Ok(Some(std::mem::take(text))),
                Ok(n) if text.len() + n > self.max => return Err(invalid("a message too long")),
                Ok(n) => text.extend_from_slice(&part[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }

    /// The message that was read whole, for whoever has the link; None for one
    /// that is not for them.
    fn message(&mut self, text: Vec<u8>) -> io::Result<Option<Vec<u8>>> {
        let stream = self.reading.take().map(|(stream, _)| stream);
        if text == BYE.as_bytes() {
            self.over = Some(Instant::now());
            return Ok(None);
        }
        // An answer comes on the stream of its request, never by itself.
        let Message { m, e, p, .. } = Message::read(&text)?;
        let message = Message {
            m,
            e: e.filter(|_| m.is_none()),
            p,
            ..Message::default()
        };
        let id = m.map(|_| {
            self.given += 1;
            self.given
        });
        if let (Some(id), Some(stream)) = (id, stream) {
            stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
            self.replies.insert(id, stream);
        }
        (m.or(e)).map(|_| message.with(id)).transpose()
    }

    /// Says goodbye. What was said before is still on its way.
    pub fn close(&mut self) {
        if !std::mem::replace(&mut self.closed, true) {
            self.links.0.lock_ok().remove(&self.link);
            let _ = self.tell(None, BYE.as_bytes());
        }
    }

    /// The same, and waits until the other side has it all, or `linger` passed.
    pub fn close_gracefully(&mut self, linger: Duration) {
        self.close();
        let (unheard, less) = &*self.unheard;
        let none = less.wait_timeout_while(unheard.lock_ok(), linger, |n| *n > 0);
        drop(none);
    }
}

impl Drop for Talks {
    fn drop(&mut self) {
        self.close();
    }
}

/// The link as a line carries it, by what the other side speaks.
pub enum Over {
    Talks(Box<Talks>),
    /// Agents 0.50 and 0.51: one talk, with TLS and lines in it.
    Whole(Stream),
}
impl Over {
    pub fn held(&self) -> &Held {
        match self {
            Self::Talks(talks) => talks.held(),
            Self::Whole(talk) => talk.held(),
        }
    }

    /// The connection to whoever has the key of digest `pin`. On a line of
    /// today it was proved already.
    pub fn prove(self, client: &Client, pin: [u8; 32]) -> Result<Conn, ConnectError> {
        match self {
            Self::Whole(talk) => {
                let tls = client.connect(Sock::Line(talk), pin, HANDSHAKE_TIMEOUT)?;
                Ok(tls.into())
            }
            Self::Talks(talks) if digest(&talks.held.peer) == pin => Ok(talks.into()),
            Self::Talks(talks) => Err(ConnectError::KeyMismatch {
                presented_unproven: talks.held.peer,
                pinned: pin,
            }),
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests;
