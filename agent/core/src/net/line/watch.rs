//! When a line is over: the watch over its ways, and the beat.

use std::sync::{atomic::Ordering, Arc, OnceLock};
use std::time::Duration;

use iroh::endpoint::{Connection, ConnectionError, WeakConnectionHandle};
use tokio::time::{sleep, timeout, Instant};

use super::{story, wake::LOOK, How, Lines, Why};

/// A computer asks this often whether the other side is there, and its home
/// too: no talk at all. That it arrived is the answer, whether or not anybody listens there.
pub(super) const BEAT: Duration = Duration::from_secs(3);
/// And a phone: the path that is dead it finds by a talk that is not answered,
/// sooner than by this.
pub(super) const BEAT_PHONE: Duration = Duration::from_secs(15);
/// How long nothing may come from the other side while it is asked. QUIC's own
/// limit is the same, but it is only the shortest: over a slow or lossy way
/// iroh waits longer, up to a minute.
pub(super) const ANSWER: Duration = Duration::from_secs(8);
/// And how long it may confirm nothing it was sent, though something comes. A
/// confirmation waits behind an upload like everything else, 13 s and more on
/// 300 kbit/s. Where nothing of ours arrives any more, the other side notices
/// first: it hears nothing, and hangs up.
const CONFIRMED: Duration = Duration::from_secs(30);
/// How many looks a line may be without any way to the other computer.
const NO_WAY: u32 = 3;

/// A line, as what ends it sees it.
#[derive(Clone)]
pub(super) struct Watched {
    pub(super) connection: WeakConnectionHandle,
    pub(super) why: Arc<OnceLock<Why>>,
    pub(super) number: u64,
    pub(super) lines: Arc<Lines>,
}
impl Watched {
    fn tell(&self, what: impl Into<String>) {
        story::tell(self.number, what);
    }

    fn end(&self, connection: &Connection, why: Why) {
        let _ = self.why.set(why);
        connection.close(0u32.into(), b"");
    }

    /// Ends it after a sleep and where no way is left, and tells its story.
    pub(super) async fn watch(self) {
        let mut woke = self.lines.woke.subscribe();
        let closed = self.connection.closed();
        tokio::pin!(closed);
        let mut without = 0;
        let mut was = None;
        loop {
            let slept = tokio::select! {
                closed = &mut closed => {
                    let here = self.why.get().copied();
                    let why = here.or_else(|| Some(why(&closed?.reason)));
                    if let Some(why) = why {
                        self.tell(format!("over: {why}"));
                    }
                    break;
                }
                Ok(()) = woke.changed() => true,
                () = sleep(LOOK) => false,
            };
            let Some(connection) = self.connection.upgrade() else {
                continue;
            };
            if slept {
                self.end(&connection, Why::Slept);
                continue;
            }
            let now = ways(&connection);
            if was.as_ref() != Some(&now) {
                self.tell(now.to_string());
            }
            if now.used.is_some() {
                without = 0;
            } else {
                without += 1;
            }
            if without >= NO_WAY {
                self.end(&connection, Why::NoWay);
            }
            was = Some(now);
        }
        self.lines.open.fetch_sub(1, Ordering::AcqRel);
    }

    /// Asks the other side again and again whether it is there. One question
    /// at a time: beside a large copy over a slow way the answer may take
    /// long, and until it comes, whatever else comes counts.
    pub(super) async fn beat(self, every: Duration) {
        loop {
            sleep(every).await;
            let Some(connection) = self.connection.upgrade() else {
                return;
            };
            let began = Instant::now();
            let asked = async {
                let (mut tx, _) = connection.open_bi().await.ok()?;
                // Before whatever else waits to go.
                let _ = tx.set_priority(1);
                tx.write_all(&[0, 0]).await.ok()?;
                let _ = tx.finish();
                tx.stopped().await.ok()
            };
            tokio::pin!(asked);
            let mut last = Heard::now(&connection);
            let (mut silent, mut unconfirmed) = (Duration::ZERO, Duration::ZERO);
            let over = loop {
                if let Ok(answer) = timeout(LOOK, &mut asked).await {
                    break answer.is_none();
                }
                let now = Heard::now(&connection);
                // Looks, not the clock: a program that stood still did not
                // listen meanwhile.
                silent = if now.came == last.came {
                    silent + LOOK
                } else {
                    Duration::ZERO
                };
                unconfirmed = if now.confirmed == last.confirmed {
                    unconfirmed + LOOK
                } else {
                    Duration::ZERO
                };
                last = now;
                if silent >= ANSWER || unconfirmed >= CONFIRMED {
                    self.end(&connection, Why::Silent);
                    break true;
                }
            };
            if over {
                return;
            }
            if began.elapsed() > LOOK {
                self.tell(format!(
                    "a beat was answered after {} ms",
                    began.elapsed().as_millis()
                ));
            }
        }
    }
}

/// What came from the other side so far.
struct Heard {
    /// Packets of any kind.
    came: u64,
    /// Confirmations of what this side sent. The other one gives them for what
    /// is new to it alone, never by itself.
    confirmed: u64,
}
impl Heard {
    fn now(connection: &Connection) -> Self {
        let all = connection.stats();
        Self {
            came: all.udp_rx.datagrams,
            confirmed: all.frame_rx.acks + all.frame_rx.path_acks,
        }
    }
}

/// The ways between the two that are open, and the one used.
#[derive(PartialEq, Eq)]
struct Ways {
    used: Option<How>,
    direct: usize,
    relay: usize,
}
impl std::fmt::Display for Ways {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let used = match self.used {
            Some(How::Direct) => "direct",
            Some(How::Relay) => "by the relay",
            None => "no way",
        };
        write!(
            f,
            "{used} (open: {} direct, {} by a relay)",
            self.direct, self.relay
        )
    }
}
fn ways(connection: &Connection) -> Ways {
    let paths = connection.paths();
    let relay = paths.iter().filter(|p| p.is_relay()).count();
    Ways {
        used: how(connection),
        direct: paths.iter().count() - relay,
        relay,
    }
}
/// iroh chooses one path for all connections to a computer, and keeps a dead one that a
/// connection of before had: then none of this line's is the chosen one, for good, and it
/// goes by what is open.
pub(super) fn how(connection: &Connection) -> Option<How> {
    let paths = connection.paths();
    let chosen = paths.iter().find(|p| p.is_selected());
    let used = chosen.or_else(|| paths.iter().next())?;
    Some(if used.is_relay() {
        How::Relay
    } else {
        How::Direct
    })
}

/// What iroh says of an end this side did not make.
pub(super) fn why(reason: &ConnectionError) -> Why {
    match reason {
        ConnectionError::ApplicationClosed(by) if by.error_code == 1u32.into() => Why::Refused,
        ConnectionError::ApplicationClosed(_) => Why::Theirs,
        ConnectionError::LocallyClosed => Why::Ours,
        _ => Why::Lost,
    }
}
