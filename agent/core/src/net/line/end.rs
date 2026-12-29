//! This computer's end: made, watched, and made again after a sleep or for a
//! relay that is back.

use std::sync::{atomic::Ordering, Weak};
use std::time::Duration;

use anyhow::Result;
use iroh::{
    endpoint::{presets, QuicTransportConfig},
    tls::CaTlsConfig,
    Endpoint, EndpointAddr, RelayMap, RelayMode, RelayProtocolVersion, RelayUrl, SecretKey,
    Watcher,
};
use tokio::{
    net::TcpStream,
    sync::watch,
    time::{sleep, timeout, Instant},
};

use super::{
    door::{met, peer, prove, Door, ANSWERS, DIALS, PROVE},
    held::{Held, A_TALK, WAITING},
    wake::{Clocks, LOOK},
    watch::{ANSWER, BEAT},
    End, Relay, Setup, LINE,
};
use crate::util::LockExt;

/// What may wait here unread of a caller that has not proved itself, in bytes.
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

pub(super) fn refused(endpoint: &Endpoint) -> bool {
    let now = endpoint.home_relay_status().get();
    now.iter().any(|relay| relay.auth_denied_reason().is_some())
}

impl End {
    pub(super) fn keep(&self, url: RelayUrl, pass: &Option<String>) {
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
    pub(super) async fn endpoint(&self) -> Option<Endpoint> {
        let mut endpoint = self.endpoint.subscribe();
        let there = endpoint.wait_for(Option::is_some).await.ok()?.clone();
        there
    }

    pub(super) async fn call(&self, endpoint: &Endpoint, at: EndpointAddr) -> Result<Held> {
        let connection = endpoint.connect(at, LINE).await?;
        let (mut tx, mut rx) = connection.open_bi().await?;
        prove(&self.id, &connection, DIALS, &mut tx).await?;
        let key = peer(&connection, ANSWERS, &mut rx).await?;
        Ok(Held::new(connection, key, &self.lines))
    }

    /// The loop that answers at this endpoint, in place of the last one.
    pub(super) fn answer(&self, endpoint: Endpoint) {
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

    pub(super) async fn watch_the_clocks(this: Weak<Self>) {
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
    pub(super) async fn watch_the_relay(this: Weak<Self>, mut woke: watch::Receiver<()>) {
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
pub(super) async fn bind(setup: &Setup, relays: &[Relay], port: Option<u16>) -> Result<Endpoint> {
    let relays = relays.iter().map(Relay::config);
    let relays = relays.collect::<Result<RelayMap>>()?;
    let roots = setup.roots.iter().cloned().map(Into::into);
    let transport = QuicTransportConfig::builder()
        .keep_alive_interval(BEAT)
        .default_path_keep_alive_interval(BEAT)
        .default_path_max_idle_timeout(ANSWER)
        .max_idle_timeout(Some(ANSWER.try_into()?))
        .stream_receive_window(A_TALK.into())
        .send_window(WAITING.into())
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
