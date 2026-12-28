//! The direct line between two computers, over iroh: hole punching where the
//! routers allow it, our own relay where not. The only file of the agent that
//! knows iroh; the rest sees a `Held` and its `Stream`s.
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
//! speak is not heard from that moment, and its line is closed.
//!
//! **When it is over.** iroh alone can keep a line that no longer works: after
//! a sleep, or where packets pass one way only. So this file decides. A line
//! ends when this computer slept (line/wake.rs), when no way to the other one
//! was left for `NO_WAY`, or when a beat had no answer for `ANSWER`. Whoever
//! reads or writes on it hears an error at that moment, and calls again. Why,
//! and what came before: `Held::why`, `Line::story`.
//!
//! **One line, many talks.** Two computers hold one line. Everything they say
//! goes over it, each talk in a `Stream` of its own that begins with a short
//! name of what it is for. A slow one does not hold up the others, up to
//! `WAITING` for the whole line.
//!
//! Blocking, like the rest of the agent; iroh's async runtime stays inside,
//! one for the process, made at the first line and never without one.

mod story;
mod wake;

use std::collections::HashMap;
use std::future::Future;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use iroh::{
    endpoint::{
        presets, Connection, ConnectionError, Incoming, IncomingAddr, QuicTransportConfig,
        RecvStream, SendStream, WeakConnectionHandle,
    },
    tls::CaTlsConfig,
    Endpoint, EndpointAddr, EndpointId, RelayConfig, RelayMap, RelayMode, RelayProtocolVersion,
    RelayUrl, SecretKey, TransportAddr, Watcher,
};
use serde::{Deserialize, Serialize};
use tokio::{
    net::TcpStream,
    runtime::Runtime,
    sync::{watch, Semaphore},
    task::JoinHandle,
    time::{sleep, timeout, Instant},
};

use self::wake::{Clocks, LOOK};
use crate::identity::Identity;
use crate::meeting::{
    address::{Address, Reach},
    join,
    signed::{self, Bytes32},
};
use crate::util::LockExt;

pub use self::story::{Event, Story, Why};

/// The kind of address this transport writes (`Reach::kind`).
pub const KIND: &str = "iroh/1";
/// What the two agree to speak, and what their proofs are for.
const LINE: &[u8] = b"line/1";
const DIALS: &[u8] = b"dials";
const ANSWERS: &[u8] = b"answers";
/// The longest proof, in bytes.
const MAX: usize = 1024;
/// The longest name of a talk.
const NAME: usize = 32;
/// The most addresses of its own a computer writes in its note.
const DIRECT: usize = 16;

/// Each side asks this often whether the other is there: a talk without a
/// name. That it arrived is the answer, whether or not anybody listens there.
const BEAT: Duration = Duration::from_secs(3);
/// How long that may take. QUIC's own limit is the same, but it is only the
/// shortest: over a slow or lossy way iroh waits longer, up to a minute.
const ANSWER: Duration = Duration::from_secs(8);
/// How long a line may be without any way to the other computer.
const NO_WAY: Duration = Duration::from_secs(3);
/// How long a caller has to prove its key, and a talk to say its name.
const PROVE: Duration = Duration::from_secs(10);
/// How long the relay and the near addresses are called before the others are
/// too. A public address that lets packets out and none in keeps iroh from
/// using the relay beside it, and on a line that is up the two exchange those
/// addresses anyway.
const NEAR_FIRST: Duration = Duration::from_secs(3);
/// The callers that are proving themselves at once: in all, and from one
/// address.
const PROVING: usize = 32;
const PROVING_EACH: usize = 4;
/// How often a held line's computer is asked about again.
const RECHECK: Duration = Duration::from_millis(500);
/// What this side may still say to a computer that may no longer speak: that
/// it was removed.
const LAST_WORD: Duration = Duration::from_secs(1);
/// The talks the other side may have open at once.
const TALKS: u32 = 64;
/// What may wait here unread, in bytes: of the whole line, and of a caller
/// that has not proved itself. A talk may have 1.25 MB of it, and what is
/// written there and not sent yet counts: beside more than six copies at once
/// the other talks wait their turn.
const WAITING: u32 = 8 << 20;
const WAITING_STRANGER: u32 = 16 << 10;
/// How long this computer is away from its relays before it looks whether one
/// answers again: where it was at one, and where it never was.
const AWAY: Duration = Duration::from_secs(2);
const AWAY_FIRST: Duration = Duration::from_secs(10);
/// How long an end that starts again waits for the last one to say goodbye.
const GOODBYE: Duration = Duration::from_millis(250);
/// Between two new starts for a relay, the shortest and the longest.
const START_AGAIN: Duration = Duration::from_secs(5);
const START_AGAIN_MAX: Duration = Duration::from_secs(60);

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

/// Whether the computer with this key may speak. It may block.
pub type Speaks = Arc<dyn Fn(&[u8; 32]) -> bool + Send + Sync>;

/// How a line goes now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// From one computer to the other, no relay between.
    Direct,
    /// Through the home's relay, which cannot read it.
    Relay,
}

/// One of the home's relays, and this computer's pass to it.
#[derive(Clone, PartialEq, Eq)]
pub struct Relay {
    pub url: String,
    pub pass: Option<String>,
}
impl Relay {
    fn config(&self) -> Result<RelayConfig> {
        let mut config = RelayConfig::from(self.url.parse::<RelayUrl>()?);
        config.auth_token = self.pass.clone();
        Ok(config)
    }
}

pub struct Setup {
    /// iroh's key: 32 random bytes, never the computer's own.
    pub address_key: [u8; 32],
    /// The UDP port to be called at without a relay; any free one for 0, or
    /// when this one is taken. `None` is by the relay alone.
    pub port: Option<u16>,
    pub relays: Vec<Relay>,
    /// Certificates (DER) to trust besides the public ones, for a relay on a
    /// private name.
    pub roots: Vec<Vec<u8>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    key: Bytes32,
}

type OnLine = Arc<dyn Fn(Held) + Send + Sync>;

/// This computer's end of all its lines.
pub struct Line(Arc<End>);

struct End {
    id: Identity,
    setup: Setup,
    /// None while it starts again (`End::start_again`).
    endpoint: watch::Sender<Option<Endpoint>>,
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
    news: watch::Sender<u64>,
}

/// What every line of this computer is told, and tells.
struct Lines {
    story: Story,
    open: AtomicUsize,
    /// This computer slept.
    woke: watch::Sender<()>,
}

impl Line {
    pub fn start(id: &Identity, setup: Setup) -> Result<Self> {
        let runtime = runtime()?;
        let endpoint = runtime.block_on(async {
            match bind(&setup, &setup.relays, setup.port).await {
                Err(e) if setup.port.is_some_and(|port| port != 0) => {
                    tracing::warn!(
                        port = setup.port,
                        error = format!("{e:#}"),
                        "line: its port is not free, so it takes another"
                    );
                    bind(&setup, &setup.relays, Some(0)).await
                }
                bound => bound,
            }
        })?;
        let end = Arc::new(End {
            id: id.clone(),
            endpoint: watch::Sender::new(Some(endpoint)),
            relays: Mutex::default(),
            old_pass: AtomicBool::new(false),
            answers: Mutex::default(),
            answering: Mutex::default(),
            closed: AtomicBool::new(false),
            lines: Arc::new(Lines {
                story: Story::default(),
                open: AtomicUsize::new(0),
                woke: watch::Sender::new(()),
            }),
            news: watch::Sender::new(0),
            setup,
        });
        for relay in &end.setup.relays {
            end.keep(relay.url.parse()?, &relay.pass);
        }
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
    pub fn reach(&self) -> Reach {
        let at = runtime().ok().and_then(|r| {
            let endpoint = async { timeout(ANSWER, self.0.endpoint()).await };
            Some(r.block_on(endpoint).ok()??.addr())
        });
        let direct = at
            .iter()
            .flat_map(|at| &at.addrs)
            .filter_map(|one| match one {
                TransportAddr::Ip(ip) => Some(ip.to_string()),
                _ => None,
            });
        Reach {
            kind: KIND.into(),
            address: self.address(),
            relays: self
                .0
                .relays
                .lock_ok()
                .iter()
                .map(|r| r.url.clone())
                .collect(),
            direct: direct.take(DIRECT).collect(),
        }
    }

    /// Adds a relay, or a newer pass to one (`old_pass`).
    pub fn set_relay(&self, relay: &Relay) -> Result<()> {
        let config = Arc::new(relay.config()?);
        self.0.keep(config.url.clone(), &relay.pass);
        // One that starts again takes them all.
        let now = self.0.endpoint.borrow().clone();
        if let Some(endpoint) = now {
            runtime()?.block_on(endpoint.insert_relay(config.url.clone(), config));
        }
        Ok(())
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

    /// The last things that happened on its lines, oldest first.
    pub fn story(&self) -> Vec<Event> {
        self.0.lines.story.all()
    }

    /// Calls the computer at `to`. Who answers is in `Held::peer`, proved: the
    /// one that signed the note, or whoever has its address since.
    pub fn dial(&self, to: &Address, wait: Duration) -> Result<Held> {
        ensure!(to.reach.kind == KIND, "a line this version cannot make");
        let id: EndpointId = to.reach.address.parse()?;
        let mut first = EndpointAddr::new(id);
        for url in &to.reach.relays {
            first = first.with_relay_url(url.parse()?);
        }
        let mut all = first.clone();
        for ip in &to.reach.direct {
            let ip: SocketAddr = ip.parse()?;
            all = all.with_ip_addr(ip);
            if near(ip.ip()) {
                first = first.with_ip_addr(ip);
            }
        }
        let (end, story) = (&self.0, &self.0.lines.story);
        let began = Instant::now();
        let called = runtime()?.block_on(async {
            let mut news = end.news.subscribe();
            loop {
                let call = async {
                    let endpoint = end.endpoint().await.context("no line here")?;
                    if !first.is_empty() && first != all {
                        story.tell(0, "calling, by the relay and near addresses");
                        let near = end.call(&endpoint, first.clone());
                        if let Ok(Ok(held)) = timeout(NEAR_FIRST, near).await {
                            return Ok(held);
                        }
                    }
                    story.tell(0, "calling, by every address");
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
            Ok(held) => story.tell(
                held.here.number,
                format!("up after {} ms", began.elapsed().as_millis()),
            ),
            Err(_) => story.tell(0, "no answer"),
        }
        called
    }

    /// Answers callers until the line is closed. Each that proves a key which
    /// `speaks` is handed to `on_line`, which must not block. Another one is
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

fn refused(endpoint: &Endpoint) -> bool {
    let now = endpoint.home_relay_status().get();
    now.iter().any(|relay| relay.auth_denied_reason().is_some())
}

impl End {
    fn keep(&self, url: RelayUrl, pass: &Option<String>) {
        let new = Relay {
            url: url.to_string(),
            pass: pass.clone(),
        };
        let mut relays = self.relays.lock_ok();
        match relays.iter_mut().find(|known| known.url == new.url) {
            Some(known) if known.pass != new.pass => {
                *known = new;
                self.old_pass.store(true, Ordering::Relaxed);
            }
            Some(_) => {}
            None => relays.push(new),
        }
    }

    /// The endpoint, once it is there.
    async fn endpoint(&self) -> Option<Endpoint> {
        let mut endpoint = self.endpoint.subscribe();
        let there = endpoint.wait_for(Option::is_some).await.ok()?.clone();
        there
    }

    async fn call(&self, endpoint: &Endpoint, at: EndpointAddr) -> Result<Held> {
        let connection = endpoint.connect(at, LINE).await?;
        let (mut tx, mut rx) = connection.open_bi().await?;
        prove(&self.id, &connection, DIALS, &mut tx).await?;
        let key = peer(&connection, ANSWERS, &mut rx).await?;
        Ok(Held::new(connection, key, &self.lines))
    }

    /// The loop that answers at this endpoint, in place of the last one.
    fn answer(&self, endpoint: Endpoint) {
        let Some((speaks, on_line)) = self.answers.lock_ok().clone() else {
            return;
        };
        let (id, lines) = (self.id.clone(), self.lines.clone());
        let answering = tokio::spawn(async move {
            let door = Door::default();
            while let Some(calling) = endpoint.accept().await {
                let Some(place) = door.place(&calling) else {
                    calling.ignore();
                    continue;
                };
                let (id, lines) = (id.clone(), lines.clone());
                let (speaks, on_line) = (speaks.clone(), on_line.clone());
                tokio::spawn(async move {
                    let met = timeout(PROVE, met(&id, calling, &speaks, &lines)).await;
                    drop(place);
                    match met {
                        Ok(Ok(held)) => {
                            lines
                                .story
                                .tell(held.here.number, "up, called by the other");
                            tokio::spawn(held.clone().keep_asking(speaks));
                            on_line(held);
                        }
                        Ok(Err(e)) => tracing::debug!(error = format!("{e:#}"), "line: refused"),
                        Err(_) => tracing::debug!("line: a caller that said nothing"),
                    }
                });
            }
        });
        if let Some(last) = self.answering.lock_ok().replace(answering) {
            last.abort();
        }
    }

    fn tell_news(&self) {
        self.news.send_modify(|n| *n += 1);
    }

    async fn watch_the_clocks(this: Weak<Self>) {
        let mut clocks = Clocks::now();
        loop {
            sleep(LOOK).await;
            let slept = clocks.slept();
            let Some(this) = this.upgrade().filter(|e| !e.closed.load(Ordering::Acquire)) else {
                return;
            };
            if slept {
                this.lines.story.tell(0, "this computer slept");
                this.lines.woke.send_replace(());
            }
        }
    }

    /// When this end starts again. After a sleep: iroh may go on for 20 seconds
    /// with a connection to the relay that died meanwhile. And when a relay that
    /// was gone answers and no line would be cut: iroh waits up to 16 seconds
    /// between two tries. It cannot be told to look sooner.
    async fn watch_the_relay(this: Weak<Self>, mut woke: watch::Receiver<()>) {
        let mut at_one = false;
        let mut since = Instant::now();
        let mut away = AWAY_FIRST;
        let (mut next, mut wait) = (since, START_AGAIN);
        loop {
            let slept = tokio::select! {
                Ok(()) = woke.changed() => true,
                () = sleep(LOOK) => false,
            };
            let Some(this) = this.upgrade().filter(|e| !e.closed.load(Ordering::Acquire)) else {
                return;
            };
            if slept {
                this.start_again().await;
                (at_one, since, away) = (false, Instant::now(), AWAY_FIRST);
                continue;
            }
            let Some(endpoint) = this.endpoint().await else {
                return;
            };
            let now = endpoint.home_relay_status().get();
            if now.iter().any(|relay| relay.is_connected()) != at_one {
                at_one = !at_one;
                since = Instant::now();
                if at_one {
                    this.lines.story.tell(0, "at its relay");
                    (away, wait) = (AWAY, START_AGAIN);
                    this.tell_news();
                } else {
                    this.lines.story.tell(0, "its relay is gone");
                }
            }
            let relays: Vec<_> = {
                let relays = this.relays.lock_ok();
                let url = |r: &Relay| r.url.parse::<RelayUrl>().ok();
                relays.iter().filter_map(url).collect()
            };
            if at_one
                || relays.is_empty()
                || since.elapsed() < away
                || Instant::now() < next
                || this.lines.open.load(Ordering::Acquire) > 0
                || refused(&endpoint)
                || !answers(&relays).await
            {
                continue;
            }
            drop(endpoint);
            this.lines.story.tell(0, "its relay answers again");
            this.start_again().await;
            next = Instant::now() + wait;
            wait = (wait * 2).min(START_AGAIN_MAX);
            (since, away) = (Instant::now(), AWAY_FIRST);
        }
    }

    async fn start_again(&self) {
        if let Some(old) = self.endpoint.send_replace(None) {
            // Whoever is calling waits for the new one.
            self.tell_news();
            // On a dead network it would wait three seconds for the goodbyes.
            let _ = timeout(GOODBYE, old.close()).await;
        }
        // The loop holds the old one, and so its port, until it ends.
        let answering = self.answering.lock_ok().take();
        if let Some(answering) = answering {
            let _ = timeout(ANSWER, answering).await;
        }
        let relays = self.relays.lock_ok().clone();
        self.old_pass.store(false, Ordering::Relaxed);
        let began = Instant::now();
        let new = loop {
            // Its own port may be free only in a moment.
            let port = match self.setup.port {
                Some(_) if began.elapsed() > ANSWER => Some(0),
                port => port,
            };
            match bind(&self.setup, &relays, port).await {
                Ok(new) => break new,
                Err(e) => tracing::warn!(error = format!("{e:#}"), "line: not started again"),
            }
            if self.closed.load(Ordering::Acquire) {
                return;
            }
            sleep(LOOK).await;
        };
        self.answer(new.clone());
        self.endpoint.send_replace(Some(new.clone()));
        if self.closed.load(Ordering::Acquire) {
            new.close().await;
        }
        self.tell_news();
    }
}

/// Whether anything answers where one of these relays is.
async fn answers(relays: &[RelayUrl]) -> bool {
    for url in relays {
        let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
            continue;
        };
        let host = host.trim_matches(['[', ']']);
        if let Ok(Ok(_)) = timeout(LOOK, TcpStream::connect((host, port))).await {
            return true;
        }
    }
    false
}

/// The sending speed is iroh's own CUBIC. It fills the queue of a slow router,
/// and a small message beside a copy waits there, 0.45 s on 20 Mbit/s. BBR3 of
/// this noq does not, and at times it gets stuck at a tenth of the speed and
/// less: https://github.com/n0-computer/noq/issues/882, and on Windows
/// https://github.com/n0-computer/noq/issues/939. Try it again when both are
/// closed: agent/lab, set `copy`, on a busy computer, 20 times.
async fn bind(setup: &Setup, relays: &[Relay], port: Option<u16>) -> Result<Endpoint> {
    let relays = relays.iter().map(Relay::config);
    let relays = relays.collect::<Result<RelayMap>>()?;
    let roots = setup.roots.iter().cloned().map(Into::into);
    let transport = QuicTransportConfig::builder()
        .keep_alive_interval(BEAT)
        .default_path_keep_alive_interval(BEAT)
        .default_path_max_idle_timeout(ANSWER)
        .max_idle_timeout(Some(ANSWER.try_into()?))
        // For the proof alone: more once that is in (`Held::new`).
        .receive_window(WAITING_STRANGER.into())
        .max_concurrent_bidi_streams(1u32.into())
        .max_concurrent_uni_streams(0u32.into())
        .datagram_receive_buffer_size(None)
        .build();
    let builder = Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::from_bytes(&setup.address_key))
        .alpns(vec![LINE.to_vec()])
        .transport_config(transport)
        .ca_tls_config(CaTlsConfig::default().with_extra_roots(roots))
        .relay_mode(RelayMode::Custom(relays))
        // Before it, a relay could use this computer's signature at another
        // relay.
        .min_relay_protocol_version(RelayProtocolVersion::V3);
    let builder = match port {
        Some(port) => builder.bind_addr(("0.0.0.0", port))?,
        None => builder.clear_ip_transports(),
    };
    Ok(builder.bind().await?)
}

/// The callers that are proving themselves.
struct Door {
    all: Arc<Semaphore>,
    each: Arc<Mutex<HashMap<String, usize>>>,
}
impl Default for Door {
    fn default() -> Self {
        Self {
            all: Arc::new(Semaphore::new(PROVING)),
            each: Arc::default(),
        }
    }
}
struct Place {
    from: String,
    each: Arc<Mutex<HashMap<String, usize>>>,
    _one: tokio::sync::OwnedSemaphorePermit,
}
impl Drop for Place {
    fn drop(&mut self) {
        let mut each = self.each.lock_ok();
        if let Some(n) = each.get_mut(&self.from) {
            *n -= 1;
            if *n == 0 {
                each.remove(&self.from);
            }
        }
    }
}
impl Door {
    fn place(&self, calling: &Incoming) -> Option<Place> {
        let from = match calling.remote_addr() {
            IncomingAddr::Ip(at) => at.ip().to_string(),
            IncomingAddr::Relay { endpoint_id, .. } => endpoint_id.to_string(),
            _ => return None,
        };
        let one = self.all.clone().try_acquire_owned().ok()?;
        let mut each = self.each.lock_ok();
        let n = each.entry(from.clone()).or_default();
        if *n >= PROVING_EACH {
            return None;
        }
        *n += 1;
        drop(each);
        Some(Place {
            from,
            each: self.each.clone(),
            _one: one,
        })
    }
}

/// A caller, once it proved its key and `speaks` knows it.
async fn met(
    id: &Identity,
    calling: Incoming,
    speaks: &Speaks,
    lines: &Arc<Lines>,
) -> Result<Held> {
    let connection = calling.await?;
    let (mut tx, mut rx) = connection.accept_bi().await?;
    let key = peer(&connection, DIALS, &mut rx).await?;
    if !asked(speaks, key).await {
        connection.close(1u32.into(), b"");
        anyhow::bail!("a computer that may not speak here");
    }
    prove(id, &connection, ANSWERS, &mut tx).await?;
    Ok(Held::new(connection, key, lines))
}

/// The question, off the runtime's own threads. No answer is a no.
async fn asked(speaks: &Speaks, key: [u8; 32]) -> bool {
    let speaks = speaks.clone();
    let asked = tokio::task::spawn_blocking(move || speaks(&key)).await;
    asked.unwrap_or(false)
}

async fn prove(id: &Identity, on: &Connection, part: &[u8], tx: &mut SendStream) -> Result<()> {
    let key = Bytes32(id.public_key().to_bytes());
    let text = signed::sign(id, LINE, &bound(on, part)?, &Proof { key })?;
    tx.write_all(&u16::try_from(text.len())?.to_be_bytes())
        .await?;
    tx.write_all(text.as_bytes()).await?;
    Ok(())
}

/// A value of this connection alone, and the part its signer has in it.
fn bound(on: &Connection, part: &[u8]) -> Result<Vec<u8>> {
    let mut value = [0; 32];
    on.export_keying_material(&mut value, LINE, b"")
        .ok()
        .context("no value of this connection")?;
    let mut out = vec![];
    join(&mut out, &[part, &value]);
    Ok(out)
}

async fn peer(on: &Connection, part: &[u8], rx: &mut RecvStream) -> Result<[u8; 32]> {
    let mut length = [0; 2];
    rx.read_exact(&mut length).await?;
    let length = usize::from(u16::from_be_bytes(length));
    ensure!(length <= MAX, "not a proof");
    let mut text = vec![0; length];
    rx.read_exact(&mut text).await?;
    let text = std::str::from_utf8(&text)?;
    let proof: Proof = signed::open(text, MAX, LINE, &bound(on, part)?, |p: &Proof| p.key.0)?;
    Ok(proof.key.0)
}

/// The line with one computer, held open. Clones are the same line. It ends by
/// `end`, by itself (the module's head), or when nobody holds it, a stream of
/// it or its `talks` any more.
#[derive(Clone)]
pub struct Held {
    connection: Connection,
    /// The key of the computer at the other end, proved.
    pub peer: [u8; 32],
    here: Arc<Here>,
}

/// What this side knows of the line. The line's own tasks hold none of it, or
/// the line would never end by itself.
struct Here {
    /// `Event::line`.
    number: u64,
    /// The other side may no longer speak: nothing of it is read.
    cut: watch::Sender<bool>,
    /// Set by whoever ended it here.
    why: Arc<OnceLock<Why>>,
    /// What the other side opened, until `talks` takes it.
    inbox: Mutex<Option<mpsc::Receiver<Opened>>>,
}
type Opened = (String, SendStream, RecvStream);

impl Held {
    /// The two proved who they are: from here on there is room for talks.
    fn new(connection: Connection, peer: [u8; 32], lines: &Arc<Lines>) -> Self {
        connection.set_receive_window(WAITING.into());
        connection.set_max_concurrent_bi_streams(TALKS.into());
        let (opened, inbox) = mpsc::channel();
        let here = Arc::new(Here {
            number: lines.story.line(),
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

    async fn keep_asking(self, speaks: Speaks) {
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

/// A line, as what ends it sees it.
#[derive(Clone)]
struct Watched {
    connection: WeakConnectionHandle,
    why: Arc<OnceLock<Why>>,
    number: u64,
    lines: Arc<Lines>,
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
    async fn watch(self) {
        let mut woke = self.lines.woke.subscribe();
        let closed = self.connection.closed();
        tokio::pin!(closed);
        let mut some = Instant::now();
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
                some = Instant::now();
            } else if some.elapsed() >= NO_WAY {
                self.end(&connection, Why::NoWay);
            }
            was = Some(now);
        }
        self.lines.open.fetch_sub(1, Ordering::AcqRel);
    }

    /// Asks the other side again and again whether it is there.
    async fn beat(self) {
        loop {
            sleep(BEAT).await;
            let Some(connection) = self.connection.upgrade() else {
                return;
            };
            if connection.close_reason().is_some() {
                return;
            }
            let heard = connection.stats().udp_rx.datagrams;
            let began = Instant::now();
            let ask = async {
                let (mut tx, _) = connection.open_bi().await.ok()?;
                // Before whatever else waits to go.
                let _ = tx.set_priority(1);
                tx.write_all(&[0]).await.ok()?;
                let _ = tx.finish();
                Some(tx)
            };
            let there = match timeout(ANSWER, ask).await {
                Ok(Some(tx)) => {
                    let left = ANSWER.saturating_sub(began.elapsed());
                    timeout(left, tx.stopped()).await.is_ok()
                }
                Ok(None) => return,
                // It could not be asked: too many talks, or too much waits. So
                // what counts is whether anything came at all.
                Err(_) => connection.stats().udp_rx.datagrams != heard,
            };
            if !there {
                return self.end(&connection, Why::Silent);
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
fn how(connection: &Connection) -> Option<How> {
    let paths = connection.paths();
    let used = paths.iter().find(|p| p.is_selected())?;
    Some(if used.is_relay() {
        How::Relay
    } else {
        How::Direct
    })
}

/// What iroh says of an end this side did not make.
fn why(reason: &ConnectionError) -> Why {
    match reason {
        ConnectionError::ApplicationClosed(by) if by.error_code == 1u32.into() => Why::Refused,
        ConnectionError::ApplicationClosed(_) => Why::Theirs,
        ConnectionError::LocallyClosed => Why::Ours,
        _ => Why::Lost,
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
fn gone(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::ConnectionReset,
        format!("the line ended ({e})"),
    )
}

/// One talk over a line, with what the link and the pipes use of a
/// `TcpStream`: blocking reads and writes under the talk's timeouts (a
/// timeout is `WouldBlock`, as a socket's is), half-closes, and clones that
/// share it.
#[derive(Clone)]
pub struct Stream(Arc<Talk>);

struct Talk {
    held: Held,
    tx: Mutex<SendStream>,
    rx: Mutex<RecvStream>,
    read_timeout: Mutex<Option<Duration>>,
    write_timeout: Mutex<Option<Duration>>,
    /// `shutdown(Read)`: reads end, as a socket's do.
    deaf: watch::Sender<bool>,
    finished: AtomicBool,
}

/// `what`, unless `limit` passes first.
async fn within<T>(
    limit: Option<Duration>,
    what: impl Future<Output = io::Result<T>>,
) -> io::Result<T> {
    match limit {
        None => what.await,
        Some(limit) => match timeout(limit, what).await {
            Ok(done) => done,
            Err(_) => Err(io::ErrorKind::WouldBlock.into()),
        },
    }
}

impl Stream {
    fn new(held: Held, tx: SendStream, rx: RecvStream) -> Self {
        Self(Arc::new(Talk {
            held,
            tx: Mutex::new(tx),
            rx: Mutex::new(rx),
            read_timeout: Mutex::default(),
            write_timeout: Mutex::default(),
            deaf: watch::Sender::new(false),
            finished: AtomicBool::new(false),
        }))
    }

    pub fn held(&self) -> &Held {
        &self.0.held
    }

    pub fn set_read_timeout(&self, d: Option<Duration>) -> io::Result<()> {
        *self.0.read_timeout.lock_ok() = d;
        Ok(())
    }

    pub fn set_write_timeout(&self, d: Option<Duration>) -> io::Result<()> {
        *self.0.write_timeout.lock_ok() = d;
        Ok(())
    }

    /// `Write`: say goodbye, reads go on. `Read`: reads end, and any reader
    /// waiting returns. `Both`: both.
    pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        if matches!(how, Shutdown::Read | Shutdown::Both) {
            self.0.deaf.send_replace(true);
        }
        if matches!(how, Shutdown::Write | Shutdown::Both)
            && !self.0.finished.swap(true, Ordering::SeqCst)
        {
            self.0.tx.lock_ok().finish().map_err(gone)?;
        }
        Ok(())
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let talk = &*self.0;
        let limit = *talk.read_timeout.lock_ok();
        let mut rx = talk.rx.lock_ok();
        let (mut deaf, mut cut) = (talk.deaf.subscribe(), talk.held.here.cut.subscribe());
        let read = async {
            tokio::select! {
                // In this order: what a computer that may not speak sent is
                // not read, even when it is here already.
                biased;
                _ = cut.wait_for(|cut| *cut) => Err(gone("removed")),
                _ = deaf.wait_for(|deaf| *deaf) => Ok(0),
                read = rx.read(buf) => Ok(read.map_err(gone)?.unwrap_or(0)),
            }
        };
        runtime()
            .map_err(io::Error::other)?
            .block_on(within(limit, read))
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let limit = *self.0.write_timeout.lock_ok();
        let mut tx = self.0.tx.lock_ok();
        let write = async { tx.write(buf).await.map_err(gone) };
        runtime()
            .map_err(io::Error::other)?
            .block_on(async { within(limit, write).await })
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
