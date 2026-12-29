//! The direct line between two computers, over iroh: hole punching where the
//! routers allow it, our own relay where not. The only folder of the agent
//! that knows iroh (this file and line/); the rest sees a `Held` and its
//! `Stream`s.
//!
//! **Whose servers.** Only the relays the host names. iroh's defaults (its
//! maker's relays and address book) are never on: the endpoint starts from
//! the preset without them.
//!
//! **Who is who.** iroh has a key of its own, which is only an address here
//! and may change with any start or any version (iroh 2.0 changes its kind).
//! After iroh's own handshake each side signs, with its computer's key, a
//! value both derive from that very connection. So a note with somebody
//! else's address leads nowhere, and a relay that lies has no line.
//!
//! **Who may speak.** The answering side asks one question, `Speaks`, as soon
//! as a caller has proved its key and before it reads anything else, and asks
//! it again for as long as the line is open. A computer that may no longer
//! speak is not heard from that moment, and its line is closed. The answer says
//! too whether it is a computer or a phone, which may less (`Held::who`).
//!
//! **When it is over.** iroh alone can keep a line that no longer works: after
//! a sleep, or where packets pass one way only. So line/watch.rs decides. A
//! line ends when this computer slept (line/wake.rs), when no way to the other
//! one was left, or when a beat had no answer. Whoever reads or writes on it
//! hears an error at that moment, and calls again. Why, and what came before:
//! `Held::why`, `story`.
//!
//! **One line, many talks.** Two computers hold one line. Everything they say
//! goes over it, each talk in a `Stream` of its own that begins with what it is
//! for (line/about.rs). One that nobody reads does not hold up the others.
//!
//! **Which words.** `PROTOCOLS`: the two take the best that both know. What a
//! computer finds that it does not know: net/SPEC.md, and change that first.
//!
//! Blocking, like the rest of the agent; iroh's async runtime stays inside,
//! one for the process, made at the first line and never without one.

mod about;
mod before;
mod door;
mod end;
mod held;
mod message;
mod relay;
mod story;
mod stream;
mod wake;
mod watch;

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayConfig, RelayUrl, SecretKey, TransportAddr};
use serde::{Deserialize, Deserializer, Serialize};
use tokio::{
    runtime::Runtime,
    sync::watch as told,
    task::JoinHandle,
    time::{timeout, Instant},
};

use self::end::{bind, refused};
use crate::identity::{node_id_of, Identity};
use crate::meeting::address::{self, Address, Way};
use crate::util::LockExt;

pub use self::{
    about::{About, Asked, No, NoTalk},
    held::{Held, Talks},
    story::{all as story, Event, Why},
    stream::Stream,
};

/// The kind of address this transport writes (`Way::kind`).
pub const KIND: &str = "iroh/1";
/// What the two may agree to speak, the best first: the one that answers takes
/// its first that the caller knows too. The name is in both proofs, so whoever
/// is between them cannot choose for them.
const PROTOCOLS: &[&[u8]] = &[b"line/2", before::LINE_1];
/// How long the relay and the near addresses are called before the others are
/// too. A public address that lets packets out and none in keeps iroh from
/// using the relay beside it, and on a line that is up the two exchange those
/// addresses anyway.
const NEAR_FIRST: Duration = Duration::from_secs(3);

fn runtime() -> Result<&'static Runtime> {
    static ONE: OnceLock<Runtime> = OnceLock::new();
    if let Some(one) = ONE.get() {
        return Ok(one);
    }
    let made = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("line")
        .enable_all()
        .build()?;
    // Two first lines at once: the loser's is dropped here, on no thread of
    // its own.
    Ok(ONE.get_or_init(|| made))
}

/// Whose end of a line it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Computer,
    /// It may less, and says less: its battery counts.
    Phone,
}

/// Who has this key, of those that may speak. It may block.
pub type Speaks = Arc<dyn Fn(&[u8; 32]) -> Option<Who> + Send + Sync>;

/// How a line goes now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// From one computer to the other, no relay between.
    Direct,
    /// Through the home's relay, which cannot read it.
    Relay,
}

/// One of the home's relays, and this computer's pass to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relay {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<String>,
}
/// A list of them, one by one: an entry this version cannot read is skipped.
pub fn relays<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Relay>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(from)?;
    let read = all.into_iter().map(serde_json::from_value);
    Ok(read.filter_map(Result::ok).collect())
}
impl Relay {
    fn config(&self) -> Result<RelayConfig> {
        let mut config = RelayConfig::from(self.url.parse::<RelayUrl>()?);
        config.auth_token = self.pass.clone();
        Ok(config)
    }
    /// The first ones that can be read, each once and with its name written as
    /// iroh does.
    fn readable(all: &[Self]) -> Vec<Self> {
        let mut out: Vec<Self> = vec![];
        for relay in all {
            let Ok(url) = relay.url.parse::<RelayUrl>() else {
                tracing::warn!("line: a relay whose address cannot be read");
                continue;
            };
            let url = url.to_string();
            if out.len() < address::RELAYS && out.iter().all(|r| r.url != url) {
                let pass = relay.pass.clone();
                out.push(Self { url, pass });
            }
        }
        out
    }
}

pub struct Setup {
    pub who: Who,
    /// iroh's key: 32 random bytes, never the computer's own.
    pub address_key: [u8; 32],
    /// The UDP port to be called at without a relay; any free one for 0, or
    /// when this one is taken. `None` is by the relay alone.
    pub port: Option<u16>,
    /// Each has an answer to the others' failing.
    pub relays: Vec<Relay>,
    /// Certificates (DER) to trust besides the public ones, for a relay on a
    /// private name.
    pub roots: Vec<Vec<u8>>,
}

type OnLine = Arc<dyn Fn(Held) + Send + Sync>;

/// This computer's end of all its lines.
pub struct Line(Arc<End>);

struct End {
    id: Identity,
    setup: Setup,
    /// `PROTOCOLS`, but in tests.
    protocols: &'static [&'static [u8]],
    /// None while it starts again (`End::start_again`).
    endpoint: told::Sender<Option<Endpoint>>,
    /// The relays it was given, with the pass of now, whether it is at them
    /// this minute or not.
    relays: Mutex<Vec<Relay>>,
    old_pass: AtomicBool,
    /// What answers callers, and the loop that does it now.
    answers: Mutex<Option<(Speaks, OnLine)>>,
    answering: Mutex<Option<JoinHandle<()>>>,
    closed: AtomicBool,
    lines: Arc<Lines>,
    /// `Line::news`.
    news: told::Sender<u64>,
}

/// What every line of this computer is told, and tells.
struct Lines {
    open: AtomicUsize,
    /// This computer slept.
    woke: told::Sender<()>,
}

impl Line {
    pub fn start(id: &Identity, setup: Setup) -> Result<Self> {
        let protocols = match setup.who {
            Who::Computer => PROTOCOLS,
            // No home of before lets one in.
            Who::Phone => &PROTOCOLS[..1],
        };
        Self::speaking(id, setup, protocols)
    }

    fn speaking(id: &Identity, setup: Setup, protocols: &'static [&'static [u8]]) -> Result<Self> {
        let relays = Relay::readable(&setup.relays);
        let runtime = runtime()?;
        let endpoint = runtime.block_on(async {
            match bind(&setup, protocols, &relays, setup.port).await {
                Err(e) if setup.port.is_some_and(|port| port != 0) => {
                    tracing::warn!(
                        port = setup.port,
                        error = format!("{e:#}"),
                        "line: its port is not free, so it takes another"
                    );
                    bind(&setup, protocols, &relays, Some(0)).await
                }
                bound => bound,
            }
        })?;
        let end = Arc::new(End {
            id: id.clone(),
            endpoint: told::Sender::new(Some(endpoint)),
            relays: Mutex::new(relays),
            old_pass: AtomicBool::new(false),
            answers: Mutex::default(),
            answering: Mutex::default(),
            closed: AtomicBool::new(false),
            lines: Arc::new(Lines {
                open: AtomicUsize::new(0),
                woke: told::Sender::new(()),
            }),
            news: told::Sender::new(0),
            setup,
            protocols,
        });
        runtime.spawn(End::watch_the_clocks(Arc::downgrade(&end)));
        let woke = end.lines.woke.subscribe();
        runtime.spawn(End::watch_the_relay(Arc::downgrade(&end), woke));
        Ok(Self(end))
    }

    /// What a pass to a relay names (`pass::For::Line`).
    pub fn address(&self) -> String {
        let key = SecretKey::from_bytes(&self.0.setup.address_key);
        key.public().to_string()
    }

    /// Waits until a relay has let this computer in.
    pub fn online(&self, wait: Duration) -> bool {
        let online = async {
            timeout(wait, async {
                self.0.endpoint().await?.online().await;
                Some(())
            })
            .await
        };
        runtime().is_ok_and(|r| matches!(r.block_on(online), Ok(Some(()))))
    }

    /// Where it is reached, for `Address::sign`: its relays, and its own
    /// addresses of now.
    pub fn way(&self) -> Way {
        let at = runtime().ok().and_then(|r| {
            let endpoint = async { timeout(watch::ANSWER, self.0.endpoint()).await };
            Some(r.block_on(endpoint).ok()??.addr())
        });
        let direct = at
            .iter()
            .flat_map(|at| &at.addrs)
            .filter_map(|one| match one {
                TransportAddr::Ip(ip) => Some(ip.to_string()),
                _ => None,
            });
        let relays = self.0.relays.lock_ok();
        Way {
            kind: KIND.into(),
            address: self.address(),
            relays: relays.iter().map(|r| r.url.clone()).collect(),
            direct: direct.take(address::DIRECT).collect(),
        }
    }

    /// Its relays from now on, each with its newest pass (`old_pass`).
    pub fn set_relays(&self, relays: &[Relay]) -> Result<()> {
        let new = Relay::readable(relays);
        let old = std::mem::replace(&mut *self.0.relays.lock_ok(), new.clone());
        let was = |url: &str| old.iter().find(|r| r.url == url);
        if new
            .iter()
            .any(|r| was(&r.url).is_some_and(|o| o.pass != r.pass))
        {
            self.0.old_pass.store(true, Ordering::Relaxed);
        }
        // One that starts again takes them all.
        let now = self.0.endpoint.borrow().clone();
        let Some(endpoint) = now else {
            return Ok(());
        };
        runtime()?.block_on(async {
            for relay in new.iter().filter(|r| was(&r.url) != Some(r)) {
                let config = Arc::new(relay.config()?);
                endpoint.insert_relay(config.url.clone(), config).await;
            }
            for gone in old.iter().filter(|o| new.iter().all(|r| r.url != o.url)) {
                endpoint.remove_relay(&gone.url.parse()?).await;
            }
            Ok(())
        })
    }

    /// Whether a pass it was given later may not be the one it shows: iroh
    /// comes back to a relay with the pass it first went there with, for as
    /// long as it runs. Only a new start takes the new one.
    pub fn old_pass(&self) -> bool {
        self.0.old_pass.load(Ordering::Relaxed)
    }

    /// Whether the relay turned this computer away.
    pub fn refused(&self) -> bool {
        self.0.endpoint.borrow().as_ref().is_some_and(refused)
    }

    /// Grows when a call that failed before may succeed now: this computer
    /// woke up, or is at its relay again. Whoever waits to call need not.
    pub fn news(&self) -> u64 {
        *self.0.news.borrow()
    }

    /// Calls the computer at `to`. Who answers is in `Held::peer`, proved: the
    /// one that signed the note, or whoever has its address since.
    pub fn dial(&self, to: &Address, wait: Duration) -> Result<Held> {
        let way = to.way(KIND);
        let way = way.context("no way there that both know: one of the two needs an update")?;
        let id: EndpointId = way.address.parse()?;
        let mut first = EndpointAddr::new(id);
        // Only the home's own relays: a note does not name others.
        let ours = self.0.relays.lock_ok().clone();
        let there = way
            .relays
            .iter()
            .filter_map(|url| url.parse::<RelayUrl>().ok());
        for url in there.filter(|url| ours.iter().any(|r| r.url == url.as_str())) {
            first = first.with_relay_url(url);
        }
        let mut all = first.clone();
        for ip in way
            .direct
            .iter()
            .filter_map(|ip| ip.parse::<SocketAddr>().ok())
        {
            all = all.with_ip_addr(ip);
            if near(ip.ip()) {
                first = first.with_ip_addr(ip);
            }
        }
        ensure!(!all.is_empty(), "no address to call");
        let end = &self.0;
        let began = Instant::now();
        let called = runtime()?.block_on(async {
            let mut news = end.news.subscribe();
            loop {
                let call = async {
                    let endpoint = end.endpoint().await.context("no line here")?;
                    if !first.is_empty() && first != all {
                        story::tell(0, "calling, by the relay and near addresses");
                        let near = end.call(&endpoint, first.clone());
                        if let Ok(Ok(held)) = timeout(NEAR_FIRST, near).await {
                            return Ok(held);
                        }
                    }
                    story::tell(0, "calling, by every address");
                    end.call(&endpoint, all.clone()).await
                };
                tokio::select! {
                    biased;
                    // Asleep, or without its relay, the call was for nothing.
                    Ok(()) = news.changed() => {}
                    called = timeout(wait, call) => {
                        break called.context("the other computer does not answer").flatten();
                    }
                }
            }
        });
        match &called {
            Ok(held) => {
                let (who, ms) = (node_id_of(&held.peer), began.elapsed().as_millis());
                let said = format!("up with {who} after {ms} ms, {}", held.protocol());
                story::tell(held.here.number, said);
            }
            Err(_) => story::tell(0, "no answer"),
        }
        called
    }

    /// Answers callers until the line is closed. Each that proves a key which
    /// `speaks` knows is handed to `on_line`, which must not block. Another one is
    /// told neither whose computer this is nor why it is refused. But whoever
    /// knows this address and is let in by the relay can learn from iroh which
    /// network addresses this computer has
    /// (https://github.com/n0-computer/iroh/issues/4807).
    pub fn answer(
        &self,
        speaks: Speaks,
        on_line: impl Fn(Held) + Send + Sync + 'static,
    ) -> Result<()> {
        *self.0.answers.lock_ok() = Some((speaks, Arc::new(on_line)));
        let _in = runtime()?.enter();
        let now = self.0.endpoint.borrow().clone();
        if let Some(endpoint) = now {
            self.0.answer(endpoint);
        }
        Ok(())
    }

    pub fn close(&self) {
        self.0.closed.store(true, Ordering::Release);
        let now = self.0.endpoint.borrow().clone();
        if let (Ok(runtime), Some(endpoint)) = (runtime(), now) {
            runtime.block_on(endpoint.close());
        }
    }
}

/// An address of the same house, or of this computer.
fn near(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local() || ip.is_loopback(),
    }
}

#[cfg(test)]
pub(crate) mod tests;
