//! One computer's line, and the talks it carries.

use std::io;
use std::sync::{atomic::Ordering, mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context, Result};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

use super::{
    door::{asked, PROVE},
    runtime, story,
    stream::Stream,
    watch::{how, why, Watched},
    How, Lines, Speaks, Why,
};
use crate::util::LockExt;

/// The longest name of a talk.
const NAME: usize = 32;
/// How often a held line's computer is asked about again.
const RECHECK: Duration = Duration::from_millis(500);
/// What this side may still say to a computer that may no longer speak: that
/// it was removed.
const LAST_WORD: Duration = Duration::from_secs(1);
/// The talks the other side may have open at once.
const TALKS: u32 = 64;
/// What may wait here unread of one talk, in bytes: what a fast copy has on its
/// way at once, 200 Mbit/s over 40 ms. Half of it is half the speed
/// (agent/lab, set `fast`).
pub(super) const A_TALK: u32 = 1 << 20;
/// And of the whole line: room for every talk both sides may open, so that
/// those nobody reads never hold up the others, however many they are. An
/// eighth more, because that much may be read and the other side not told yet.
/// It is a limit, not memory that is set aside: 146 MB, for a computer of the
/// home alone.
pub(super) const WAITING: u32 = 2 * TALKS * A_TALK / 7 * 8;

/// The line with one computer, held open. Clones are the same line. It ends by
/// `end`, by itself (the module's head), or when nobody holds it, a stream of
/// it or its `talks` any more.
#[derive(Clone)]
pub struct Held {
    pub(super) connection: Connection,
    /// The key of the computer at the other end, proved.
    pub peer: [u8; 32],
    pub(super) here: Arc<Here>,
}

/// What this side knows of the line. The line's own tasks hold none of it, or
/// the line would never end by itself.
pub(super) struct Here {
    /// `Event::line`.
    pub(super) number: u64,
    /// The other side may no longer speak: nothing of it is read.
    pub(super) cut: watch::Sender<bool>,
    /// Set by whoever ended it here.
    why: Arc<OnceLock<Why>>,
    /// What the other side opened, until `talks` takes it.
    inbox: Mutex<Option<mpsc::Receiver<Opened>>>,
}
type Opened = (String, SendStream, RecvStream);

impl Held {
    /// The two proved who they are: from here on there is room for talks.
    pub(super) fn new(connection: Connection, peer: [u8; 32], lines: &Arc<Lines>) -> Self {
        connection.set_receive_window(WAITING.into());
        connection.set_max_concurrent_bi_streams(TALKS.into());
        let (opened, inbox) = mpsc::channel();
        let here = Arc::new(Here {
            number: story::line(),
            cut: watch::Sender::new(false),
            why: Arc::default(),
            inbox: Mutex::new(Some(inbox)),
        });
        let watched = Watched {
            connection: connection.weak_handle(),
            why: here.why.clone(),
            number: here.number,
            lines: lines.clone(),
        };
        lines.open.fetch_add(1, Ordering::AcqRel);
        tokio::spawn(watched.clone().watch());
        tokio::spawn(watched.beat());
        tokio::spawn(hear(connection.clone(), here.cut.subscribe(), opened));
        Self {
            connection,
            peer,
            here,
        }
    }

    pub(super) async fn keep_asking(self, speaks: Speaks) {
        let (connection, peer) = (self.connection.weak_handle(), self.peer);
        let here = Arc::downgrade(&self.here);
        drop(self);
        loop {
            sleep(RECHECK).await;
            match connection.upgrade() {
                Some(c) if c.close_reason().is_none() => {}
                _ => return,
            }
            if !asked(&speaks, peer).await {
                break;
            }
        }
        if let Some(here) = here.upgrade() {
            here.cut.send_replace(true);
            let _ = here.why.set(Why::Refused);
        }
        sleep(LAST_WORD).await;
        if let Some(connection) = connection.upgrade() {
            connection.close(1u32.into(), b"");
        }
    }

    /// `None` between two ways.
    pub fn how(&self) -> Option<How> {
        how(&self.connection)
    }

    pub fn ended(&self) -> bool {
        *self.here.cut.borrow() || self.connection.close_reason().is_some()
    }

    /// Why it is over; `None` while it is not.
    pub fn why(&self) -> Option<Why> {
        if !self.ended() {
            return None;
        }
        let here = self.here.why.get().copied();
        here.or_else(|| Some(why(&self.connection.close_reason()?)))
    }

    pub fn end(&self) {
        let _ = self.here.why.set(Why::Ours);
        self.connection.close(0u32.into(), b"");
    }

    /// A new talk, for `what`. The other side hears of it with its first
    /// bytes.
    pub fn open(&self, what: &str, within: Duration) -> io::Result<Stream> {
        let name = u8::try_from(what.len()).ok().filter(|n| *n > 0);
        let name = name.filter(|n| usize::from(*n) <= NAME);
        let name = name.ok_or(io::ErrorKind::InvalidInput)?;
        let open = async {
            let (mut tx, rx) = self.connection.open_bi().await.map_err(gone)?;
            let mut head = vec![name];
            head.extend_from_slice(what.as_bytes());
            tx.write_all(&head).await.map_err(gone)?;
            Ok(Stream::new(self.clone(), tx, rx))
        };
        let runtime = runtime().map_err(io::Error::other)?;
        runtime.block_on(async {
            match timeout(within, open).await {
                Ok(opened) => opened,
                Err(_) => Err(io::ErrorKind::TimedOut.into()),
            }
        })
    }

    /// The talks the other side opens, until the line ends; for one listener.
    pub fn talks(&self) -> Result<Talks> {
        let inbox = self.here.inbox.lock_ok().take();
        Ok(Talks {
            held: self.clone(),
            inbox: inbox.context("somebody listens already")?,
        })
    }
}

/// What the other side opens on a line, each with its name.
pub struct Talks {
    held: Held,
    inbox: mpsc::Receiver<Opened>,
}
impl Talks {
    fn talk(&self, (name, tx, rx): Opened) -> (String, Stream) {
        (name, Stream::new(self.held.clone(), tx, rx))
    }
    pub fn recv(&self) -> Result<(String, Stream), mpsc::RecvError> {
        Ok(self.talk(self.inbox.recv()?))
    }
    pub fn recv_timeout(&self, wait: Duration) -> Result<(String, Stream), mpsc::RecvTimeoutError> {
        Ok(self.talk(self.inbox.recv_timeout(wait)?))
    }
}

/// Takes what the other side opens. A talk that does not say what it is for is
/// dropped, as a beat is.
async fn hear(connection: Connection, cut: watch::Receiver<bool>, opened: mpsc::Sender<Opened>) {
    // Nobody holds the line any more.
    let mut left = cut.clone();
    let left = left.wait_for(|_| false);
    tokio::pin!(left);
    loop {
        let (tx, mut rx) = tokio::select! {
            _ = &mut left => return,
            talk = connection.accept_bi() => match talk {
                Ok(talk) => talk,
                Err(_) => return,
            },
        };
        let (cut, opened) = (cut.clone(), opened.clone());
        tokio::spawn(async move {
            let named = timeout(PROVE, name(&mut rx)).await;
            if let (Ok(Some(name)), false) = (named, *cut.borrow()) {
                let _ = opened.send((name, tx, rx));
            }
        });
    }
}

async fn name(rx: &mut RecvStream) -> Option<String> {
    let mut length = [0];
    rx.read_exact(&mut length).await.ok()?;
    let length = usize::from(length[0]);
    if length == 0 || length > NAME {
        return None;
    }
    let mut name = vec![0; length];
    rx.read_exact(&mut name).await.ok()?;
    String::from_utf8(name).ok()
}

/// Every end of a line is the connection's, never a wait that ran out:
/// `TimedOut` is what a caller's own timeout says.
pub(super) fn gone(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::ConnectionReset,
        format!("the line ended ({e})"),
    )
}
