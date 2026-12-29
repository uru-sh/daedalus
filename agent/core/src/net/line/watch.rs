//! When a line is over: the watch over its ways, and the beat.

use std::sync::{atomic::Ordering, Arc, OnceLock};
use std::time::Duration;

use iroh::endpoint::{Connection, ConnectionError, WeakConnectionHandle};
use tokio::time::{sleep, timeout, Instant};

use super::{wake::LOOK, How, Lines, Why};

/// Each side asks this often whether the other is there: a talk without a
/// name. That it arrived is the answer, whether or not anybody listens there.
pub(super) const BEAT: Duration = Duration::from_secs(3);
/// How long the other side may confirm nothing while it is asked. QUIC's own
/// limit is the same, but it is only the shortest: over a slow or lossy way
/// iroh waits longer, up to a minute.
pub(super) const ANSWER: Duration = Duration::from_secs(8);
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
        self.lines.story.tell(self.number, what);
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
    /// long, and until it comes, whatever else the other side confirms says
    /// that it hears this one. That anything came from it does not: it may
    /// send and hear nothing.
    pub(super) async fn beat(self) {
        loop {
            sleep(BEAT).await;
            let Some(connection) = self.connection.upgrade() else {
                return;
            };
            let began = Instant::now();
            let asked = async {
                let (mut tx, _) = connection.open_bi().await.ok()?;
                // Before whatever else waits to go.
                let _ = tx.set_priority(1);
                tx.write_all(&[0]).await.ok()?;
                let _ = tx.finish();
                tx.stopped().await.ok()
            };
            tokio::pin!(asked);
            let mut last = confirmed(&connection);
            let mut quiet = Duration::ZERO;
            let over = loop {
                if let Ok(answer) = timeout(LOOK, &mut asked).await {
                    break answer.is_none();
                }
                let now = confirmed(&connection);
                // Looks, not the clock: a program that stood still did not
                // listen meanwhile.
                quiet = if now == last {
                    quiet + LOOK
                } else {
                    Duration::ZERO
                };
                last = now;
                if quiet >= ANSWER {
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

/// How often the other side has confirmed something this one sent. It does so
/// for what is new to it alone, never by itself.
fn confirmed(connection: &Connection) -> u64 {
    let heard = connection.stats().frame_rx;
    heard.acks + heard.path_acks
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
pub(super) fn how(connection: &Connection) -> Option<How> {
    let paths = connection.paths();
    let used = paths.iter().find(|p| p.is_selected())?;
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
