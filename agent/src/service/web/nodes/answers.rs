//! The home's side of a model name with several computers (card 11.8,
//! controller/models.rs): what is known now of each computer, the way to its
//! models, its wake-up call, and the outside service.
//!
//! **The way** is the computer's direct line, whose other end asks its owner's
//! settings itself (`talk::MODEL`, node/models.rs), and whose no is the last word.
//! Agent 0.50, which knows no such talk, is asked at its address on the home's
//! network until it is updated (`Registry::in_the_clear`).
//!
//! **What is known** is read again for each request: the file with the names,
//! whether each computer belongs and is connected, and what it allows. Only
//! its list of models is up to `FRESH` old here, on top of its own report's
//! age.
use super::super::reports::date_parse;
use super::gateway::{inputs_for, stored_bindings, with_store, Http, Inputs};
use crate::api::wire::NodeSummary;
use crate::controller::link::Registry;
use crate::controller::models::{by_line, Limits, Outside, Router, Seen, Way, World};
use crate::core::allow::Entry;
use crate::link::wire::NodeState;
use crate::net::Sock;
use crate::util::{write_atomic, Access, LockExt};
use anyhow::Context as _;
use daedalus_controller_core::litellm::{offered, offers, Door, Read};
use daedalus_controller_core::models::{able, Candidate, Live, Not};
use daedalus_controller_core::render::nodes::{Binding, BOX};
use std::collections::HashMap;
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const KEY: &str = "models-key";
/// How long a reading of the computers' lists serves the next requests.
const FRESH: Duration = Duration::from_secs(2);
const DIAL: Duration = Duration::from_secs(3);
/// How long an outside service may say nothing.
const OUTSIDE: Duration = Duration::from_secs(600);

struct Running {
    router: Arc<Router>,
    to: Door,
}
static RUNNING: OnceLock<Running> = OnceLock::new();

/// Where the gateway sends the names given to computers; None on a server
/// that has no way in for it.
pub(super) fn way_in() -> Option<Door> {
    RUNNING.get().map(|r| r.to.clone())
}

pub(super) fn router() -> Option<&'static Arc<Router>> {
    RUNNING.get().map(|r| &r.router)
}

/// Answers the gateway at the socket nix names (`DAEDALUS_MODELS_SOCKET`),
/// which `DAEDALUS_MODELS_URL` leads to. Without them names go as before.
pub(in crate::service) fn start(registry: Option<&Arc<Registry>>, dir: &Path) {
    let socket = std::env::var_os("DAEDALUS_MODELS_SOCKET").map(PathBuf::from);
    let url = std::env::var("DAEDALUS_MODELS_URL").ok();
    let (Some(socket), Some(url), Some(registry)) = (socket, url, registry) else {
        return;
    };
    if let Err(e) = open(registry, dir, &socket, url) {
        tracing::error!(error = format!("{e:#}"), "models: no computer is chosen");
    }
}

fn open(registry: &Arc<Registry>, dir: &Path, socket: &Path, url: String) -> anyhow::Result<()> {
    let peer = crate::service::edge::adapter_uid("MODELS").context("DAEDALUS_MODELS_UID")?;
    let key = key(&dir.join(KEY))?;
    let world = Home {
        registry: registry.clone(),
        read: Mutex::default(),
    };
    let router = Arc::new(Router::new(Box::new(world), key.clone(), Limits::default()));
    crate::controller::models::listen(router.clone(), socket, peer)?;
    let to = Door { url, key };
    let _ = RUNNING.set(Running { router, to });
    Ok(())
}

/// The word the gateway shows, made here once.
fn key(file: &Path) -> anyhow::Result<String> {
    if let Ok(known) = std::fs::read_to_string(file) {
        if known.len() == 64 {
            return Ok(known);
        }
    }
    let mut bytes = [0; 32];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut bytes);
    let made = hex::encode(bytes);
    write_atomic(file, made.as_bytes(), Access::Private)?;
    Ok(made)
}

struct Home {
    registry: Arc<Registry>,
    read: Mutex<Option<(Instant, Arc<Inputs>)>>,
}

/// `http://name:port` as an address to dial, and the name to say there.
fn address(base: &str) -> Option<&str> {
    base.strip_prefix("http://")?.split('/').next()
}

/// The call every sleeping computer's network card listens for.
fn call(mac: &str) -> Option<Vec<u8>> {
    let mac = mac.replace(['-', ':'], "");
    let mac = hex::decode(mac).ok().filter(|m| m.len() == 6)?;
    let mut all = vec![0xff; 6];
    all.extend(mac.repeat(16));
    Some(all)
}

impl Home {
    fn inputs(&self) -> Option<Arc<Inputs>> {
        let mut held = self.read.lock_ok();
        if let Some((at, read)) = &*held {
            if at.elapsed() < FRESH {
                return Some(read.clone());
            }
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        let export = std::env::var_os("DAEDALUS_CONTROLLER_EXPORT").map(PathBuf::from);
        let now = chrono::Utc::now().timestamp_millis() as f64;
        let read = runtime.block_on(inputs_for(export.as_deref(), now, false));
        let read = read
            .map_err(|error| tracing::warn!(error, "models: the computers could not be read"))
            .ok()?;
        let read = Arc::new(read);
        *held = Some((Instant::now(), read.clone()));
        Some(read)
    }

    fn live(&self, machine: &str) -> (Live, Option<NodeSummary>) {
        if machine == BOX {
            let live = Live {
                belongs: true,
                connected: true,
                allows: true,
            };
            return (live, None);
        }
        let node = self.registry.get(machine, false).ok().map(|d| d.node);
        let key = node.as_ref().and_then(key_of);
        let live = Live {
            belongs: key.is_some_and(|k| self.registry.may_speak(&k))
                && node
                    .as_ref()
                    .is_some_and(|n| n.state == NodeState::Approved),
            connected: node.as_ref().is_some_and(|n| n.connected),
            allows: node
                .as_ref()
                .and_then(|n| n.status.as_ref())
                .is_none_or(|s| s.allow.permits(Entry::Providers)),
        };
        (live, node)
    }

    fn seen(&self, name: &str, binding: &Binding) -> Option<Seen> {
        let read = self.inputs()?;
        let now = chrono::Utc::now().timestamp_millis() as f64;
        let computers = binding.computers().into_iter().map(|c| {
            let at = format!("{}/{}", c.machine, c.kind);
            let (live, node) = self.live(&c.machine);
            let mine = |r: &&Read| r.provider.machine == c.machine && r.provider.kind == c.kind;
            let reported = read.received.get(&c.machine).and_then(|t| date_parse(t));
            Candidate {
                able: able(
                    read.reads.iter().find(mine),
                    read.policies.get(&at),
                    (&c.model, name),
                    live,
                    reported,
                    now,
                ),
                name: match c.machine == BOX {
                    true => "Your home".into(),
                    false => self
                        .registry
                        .node_name(&c.machine)
                        .or_else(|| node.and_then(|n| n.hostname))
                        .unwrap_or_else(|| "A computer that left".into()),
                },
                machine: c.machine,
                kind: c.kind,
                model: c.model,
                waiting: 0,
            }
        });
        Some(Seen {
            computers: computers.collect(),
            wake: binding.wake,
            outside: binding.outside.clone(),
        })
    }

    /// A model that a computer offers and no person assigned: the name's one
    /// computer (`litellm::offered_at`).
    fn offered(&self, name: &str) -> Option<(String, Binding)> {
        let (machine, kind, alias) = offered(name)?;
        let read = self.inputs()?;
        let at = |r: &&Read| r.provider.machine == machine && r.provider.kind == kind;
        let its = read.reads.iter().find(at)?;
        let policies = read.policies.get(&format!("{machine}/{kind}"));
        let mut all = offers(&its.reading, policies).into_iter();
        let binding = Binding {
            machine: Some(machine.into()),
            kind: kind.into(),
            model: all.find(|o| o.offer && o.alias == alias)?.model,
            ..Binding::default()
        };
        its.provider.offered.then(|| (alias.into(), binding))
    }

    /// None: it has no line, or does not know this talk.
    fn by_line(&self, key: &[u8; 32], kind: &str) -> Option<Result<Sock, Not>> {
        by_line(&self.registry.line()?.held(key)?, kind)
    }
}

/// The way the line gave. Where it said nothing, agent 0.50 alone is asked over
/// the home's network (`Registry::in_the_clear`), and this goes with it.
fn or_in_the_clear(line: Option<Result<Sock, Not>>, before: bool, host: &str) -> Result<Sock, Not> {
    match line {
        Some(said) => said,
        None if before => dial(host),
        None => Err(Not::Silent),
    }
}

fn dial(host: &str) -> Result<Sock, Not> {
    let mut all = host.to_socket_addrs().map_err(|_| Not::Silent)?;
    let dial = |at| TcpStream::connect_timeout(&at, DIAL).ok();
    let sock = all.find_map(dial).ok_or(Not::Silent)?;
    let _ = sock.set_nodelay(true);
    Ok(Sock::Tcp(sock))
}

fn key_of(node: &NodeSummary) -> Option<[u8; 32]> {
    hex::decode(&node.public_key).ok()?.try_into().ok()
}

impl World for Home {
    fn names(&self) -> Vec<String> {
        let all = stored_bindings().unwrap_or_default();
        all.into_keys().collect()
    }

    fn look(&self, name: &str) -> Option<Seen> {
        if let Some(binding) = stored_bindings()?.get(name) {
            return self.seen(name, binding);
        }
        let (alias, binding) = self.offered(name)?;
        self.seen(&alias, &binding)
    }

    fn still(&self, name: &str, c: &Candidate) -> Result<(), Not> {
        let (live, _) = self.live(&c.machine);
        if !live.belongs {
            return Err(Not::Left);
        }
        if !live.allows {
            return Err(Not::Refused);
        }
        // An unreadable file changes nothing.
        if let Some(all) = stored_bindings() {
            let offered = || self.offered(name).map(|(_, binding)| binding);
            let given = all.get(name).cloned().or_else(offered);
            let given = given.is_some_and(|b| {
                let same = |g: &daedalus_controller_core::render::nodes::Computer| {
                    g.machine == c.machine && g.kind == c.kind
                };
                b.computers().iter().any(same)
            });
            if !given {
                return Err(Not::Off);
            }
        }
        live.connected.then_some(()).ok_or(Not::Asleep)
    }

    fn open(&self, c: &Candidate) -> Result<Way, Not> {
        let path = match c.kind.as_str() {
            crate::node::models::LEMONADE => "/api/v1",
            _ => "/v1",
        };
        let read = self.inputs().ok_or(Not::Silent)?;
        let mine = |r: &&Read| r.provider.machine == c.machine && r.provider.kind == c.kind;
        let base = read.reads.iter().find(mine).ok_or(Not::Left)?;
        let host = address(&base.provider.base).ok_or(Not::Silent)?;
        let (_, node) = self.live(&c.machine);
        // This server's own are on it.
        let sock = if c.machine == BOX {
            dial(host)?
        } else {
            let key = node.as_ref().and_then(key_of).ok_or(Not::Left)?;
            let before = self.registry.in_the_clear(&key);
            or_in_the_clear(self.by_line(&key, &c.kind), before, host)?
        };
        Ok(Way {
            sock,
            host: host.into(),
            path,
        })
    }

    fn wake(&self, machine: &str) -> Result<(), String> {
        let (_, node) = self.live(machine);
        let mac = node.and_then(|n| n.mac);
        let call = mac
            .as_deref()
            .and_then(call)
            .ok_or("cannot be woken, because the address of its network card is not known")?;
        let sent = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
            s.set_broadcast(true)?;
            s.send_to(&call, "255.255.255.255:9")
        });
        sent.map(drop)
            .map_err(|_| "could not be called on your network".into())
    }

    fn outside(
        &self,
        model: &str,
        ask: &str,
        kind: &str,
        body: Vec<u8>,
    ) -> Result<Outside, String> {
        if !is_outside(model) {
            return Err("is not one your home uses any more".into());
        }
        let gateway = Http::from_env().ok_or("cannot be reached: LiteLLM is off")?;
        gateway.pass(ask, kind, body, OUTSIDE)
    }
}

/// Whether `model` is a name an outside service answers for, and no
/// computer's: a name never leads back to itself.
pub(super) fn is_outside(model: &str) -> bool {
    let bound = stored_bindings().is_none_or(|b| b.contains_key(model));
    let sources = with_store(|s| s.sources());
    !bound
        && sources.is_ok_and(|all| {
            let on = |k: &daedalus_store::sources::Kept| k.source.on && !k.source.leaving;
            all.iter().any(|k| on(k) && k.source.answers(model))
        })
}

/// The names a person can choose from; a service may answer for more.
pub(super) fn outside_names() -> Vec<String> {
    let sources = with_store(|s| s.sources()).unwrap_or_default();
    let mut all: Vec<_> = sources.iter().flat_map(|k| k.source.names()).collect();
    all.sort();
    all.dedup();
    all
}

/// The computers of every name that was given to some, as they are now.
pub(super) fn live() -> HashMap<String, Vec<Candidate>> {
    let (Some(router), Some(all)) = (router(), stored_bindings()) else {
        return HashMap::new();
    };
    let seen = |name: String| Some((name.clone(), router.look(&name)?.computers));
    all.into_keys().filter_map(seen).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_up_call() {
        let all = call("02:00:5e:10:00:ff").unwrap();
        assert_eq!(all.len(), 102);
        assert_eq!(&all[..8], [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 2, 0]);
        assert_eq!(call("02-00-5E-10-00-FF"), Some(all));
        assert_eq!(call("nothing"), None);
        assert_eq!(
            address("http://studio.lan:13305/"),
            Some("studio.lan:13305")
        );
    }

    /// A computer that says why, by the kind of models it is asked for.
    #[test]
    fn no_computer_but_agent_0_50_is_asked_in_the_clear() {
        use crate::identity::Identity;
        use daedalus_core::meeting::address::Address;
        use daedalus_core::net::line::{Line, No, Setup, Who};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let host = server.local_addr().unwrap().to_string();
        let start = |id: &Identity| {
            let setup = Setup {
                who: Who::Computer,
                address_key: *Identity::generate().seed(),
                port: Some(0),
                relays: vec![],
            };
            Line::start(id, setup).unwrap()
        };
        let id = Identity::generate();
        let (computer, home) = (start(&id), start(&Identity::generate()));
        let answers = |held: daedalus_core::net::line::Held| {
            std::thread::spawn(move || {
                let talks = held.talks().unwrap();
                while let Ok(asked) = talks.recv() {
                    match asked.about.to.as_deref() {
                        Some("known") => drop(asked.yes()),
                        Some("not known") => asked.no(No::Unknown, ""),
                        Some("not allowed") => asked.no(No::NotAllowed, ""),
                        Some("not here") => asked.no(No::NotHere, ""),
                        Some("busy") => asked.no(No::Busy, ""),
                        _ => drop(asked),
                    }
                }
            });
        };
        computer
            .answer(Arc::new(|_| Some(Who::Computer)), answers)
            .unwrap();
        let mut way = computer.way();
        let port = way.direct[0].rsplit_once(':').unwrap().1.to_string();
        way.direct = vec![format!("127.0.0.1:{port}")];
        let note = Address::sign(&id, 1, vec![way]).unwrap();
        let note = Address::open(&note, &id.public_key().to_bytes()).unwrap();
        let held = home.dial(&note, Duration::from_secs(10)).unwrap();
        let ask = |kind: &str| or_in_the_clear(by_line(&held, kind), false, &host);

        assert!(matches!(ask("known"), Ok(Sock::Line(_))));
        for (kind, not) in [
            ("not allowed", Not::Refused),
            ("not here", Not::Silent),
            ("busy", Not::Silent),
            ("not known", Not::Silent),
            ("says nothing", Not::Silent),
        ] {
            assert_eq!(ask(kind).err(), Some(not), "{kind}");
        }
        // The last word, whoever says it.
        let said = or_in_the_clear(by_line(&held, "not allowed"), true, &host);
        assert_eq!(said.err(), Some(Not::Refused));
        assert!(server.accept().is_err(), "it went on after a no");
        // Its line is down.
        assert_eq!(or_in_the_clear(None, false, &host).err(), Some(Not::Silent));
        assert!(server.accept().is_err(), "it was asked in the clear");
        // Agent 0.50 knows no such talk.
        assert!(matches!(
            or_in_the_clear(None, true, &host),
            Ok(Sock::Tcp(_))
        ));
        assert!(server.accept().is_ok());
    }

    #[test]
    fn the_word_is_made_once() {
        let dir = std::env::temp_dir().join(format!("models-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let made = key(&dir.join(KEY)).unwrap();
        assert!(made.len() == 64 && key(&dir.join(KEY)).unwrap() == made);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
