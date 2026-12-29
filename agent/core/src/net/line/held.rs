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
    about::{self, About, Asked, First, No, NoTalk, Said},
    before,
    door::{asked, PROVE},
    runtime, story,
    stream::Stream,
    watch::{how, why, Watched},
    How, Lines, Speaks, Who, Why,
};
use crate::util::LockExt;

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
    /// The key of the other end, proved.
    pub peer: [u8; 32],
    pub who: Who,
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
type Opened = (About, SendStream, RecvStream);

impl Held {
    /// The two proved who they are: from here on there is room for talks.
    /// `beat`: how often this side asks whether the other is there.
    pub(super) fn new(
        connection: Connection,
        (peer, who): ([u8; 32], Who),
        beat: Option<Duration>,
        lines: &Arc<Lines>,
    ) -> Self {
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
        if let Some(every) = beat {
            tokio::spawn(watched.beat(every));
        }
        let new = Self {
            connection,
            peer,
            who,
            here,
        };
        let (on, cut) = (new.connection.clone(), new.here.cut.subscribe());
        tokio::spawn(hear(on, new.old(), cut, opened));
        new
    }

    /// What the two agreed to speak.
    pub fn protocol(&self) -> std::borrow::Cow<'_, str> {
        String::from_utf8_lossy(self.connection.alpn())
    }

    /// Whether the other side is agent 0.50.
    pub fn old(&self) -> bool {
        self.connection.alpn() == before::LINE_1
    }

    pub(super) async fn keep_asking(self, speaks: Speaks) {
        let (connection, peer, who) = (self.connection.weak_handle(), self.peer, self.who);
        let here = Arc::downgrade(&self.here);
        drop(self);
        loop {
            sleep(RECHECK).await;
            match connection.upgrade() {
                Some(c) if c.close_reason().is_none() => {}
                _ => return,
            }
            if asked(&speaks, peer).await != Some(who) {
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

    /// A new talk, once the other side said yes to what it is `about`.
    pub fn open(&self, about: impl Into<About>, within: Duration) -> Result<Stream, NoTalk> {
        let about = about.into();
        if !about.fits() {
            return Err(NoTalk::silent("not what a talk can be about"));
        }
        let mut waited = false;
        let mut cut = self.here.cut.subscribe();
        let open = async {
            let (mut tx, mut rx) = self.connection.open_bi().await.map_err(NoTalk::silent)?;
            if self.old() {
                before::ask(&about, &mut tx).await?;
            } else {
                about::ask(&about, (&mut tx, &mut rx), &mut waited).await?;
            }
            Ok(Stream::new(self.clone(), tx, rx))
        };
        let runtime = runtime().map_err(NoTalk::silent)?;
        let opened = runtime.block_on(async {
            tokio::select! {
                // What a computer that may not speak answers is not read.
                biased;
                _ = cut.wait_for(|cut| *cut) => Some(Err(NoTalk::silent("removed"))),
                opened = timeout(within, open) => opened.ok(),
            }
        });
        opened.unwrap_or_else(|| {
            Err(match waited {
                true => NoTalk::said(No::Asleep, ""),
                false => NoTalk::silent("nothing was said in time"),
            })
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

/// What the other side opens on a line, each to be answered.
pub struct Talks {
    held: Held,
    inbox: mpsc::Receiver<Opened>,
}
impl Talks {
    fn asked(&self, (about, tx, rx): Opened) -> Asked {
        Asked {
            about,
            held: self.held.clone(),
            tx,
            rx,
        }
    }
    pub fn recv(&self) -> Result<Asked, mpsc::RecvError> {
        Ok(self.asked(self.inbox.recv()?))
    }
    pub fn recv_timeout(&self, wait: Duration) -> Result<Asked, mpsc::RecvTimeoutError> {
        Ok(self.asked(self.inbox.recv_timeout(wait)?))
    }
}

/// Takes what the other side opens. A stream that says nothing in time is
/// dropped, as a beat is; one that cannot be read is told so.
async fn hear(
    connection: Connection,
    old: bool,
    cut: watch::Receiver<bool>,
    opened: mpsc::Sender<Opened>,
) {
    // Nobody holds the line any more.
    let mut left = cut.clone();
    let left = left.wait_for(|_| false);
    tokio::pin!(left);
    loop {
        let (mut tx, mut rx) = tokio::select! {
            _ = &mut left => return,
            talk = connection.accept_bi() => match talk {
                Ok(talk) => talk,
                Err(_) => return,
            },
        };
        let (cut, opened) = (cut.clone(), opened.clone());
        tokio::spawn(async move {
            let first = async {
                match old {
                    true => before::first(&mut rx).await,
                    false => about::first(&mut rx).await,
                }
            };
            let Ok(Ok(first)) = timeout(PROVE, first).await else {
                return;
            };
            if *cut.borrow() {
                return;
            }
            match first {
                First::Beat => {}
                First::About(about) => drop(opened.send((about, tx, rx))),
                First::Unreadable if old => {}
                First::Unreadable => {
                    let no = Said::No(NoTalk::said(No::Unknown, ""));
                    let _ = timeout(PROVE, about::answer(&mut tx, &no)).await;
                }
            }
        });
    }
}

/// Every end of a line is the connection's, never a wait that ran out:
/// `TimedOut` is what a caller's own timeout says.
pub(super) fn gone(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::ConnectionReset,
        format!("the line ended ({e})"),
    )
}
