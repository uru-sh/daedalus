//! The three processes of a case. What they say goes to their `.out`, one
//! JSON object a line; every small message of the caller to `pings`.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{mpsc, Arc};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use daedalus_core::identity::Identity;
use daedalus_core::meeting::pass::{For, Pass};
use daedalus_core::net::line::{Held, How, Line, Relay, Stream};
use serde_json::{json, Value};

use crate::wire::{self, news, open, story, why, Keep};

/// The relays by name. The second is there in some cases (`LAB_RELAYS`).
pub const RELAYS: [&str; 2] = ["relay.test", "relay2.test"];
/// Their certificates, for DAEDALUS_RELAY_ROOTS.
pub const ROOTS: &str = "roots.pem";
/// The agent's own patience with a call (net/home/node.rs).
const CALL: Duration = Duration::from_secs(8);
const OPEN: Duration = Duration::from_secs(5);
const PING: Duration = Duration::from_millis(50);
/// The computers that call, as their files are named.
const CALLERS: [&str; 2] = ["node", "second"];
/// What nobody but the two computers may ever see: in every talk of a case, and in the
/// app of the phone's. A recording of any network has to miss it.
pub const WORD: &str = "what-we-said-at-home-stays-at-home";
/// And has to find this one, that each side sends in the clear.
pub const CLEAR: &str = "anybody-on-the-way-reads-this";
/// Where a home answers its phone without a line.
pub const PORT: u16 = 7788;
/// A small talk runs alone this long before the copies begin.
const ALONE: Duration = Duration::from_secs(5);

pub fn var<T: std::str::FromStr>(name: &str, or: T) -> T {
    let said = std::env::var(name).ok();
    said.and_then(|v| v.parse().ok()).unwrap_or(or)
}
/// The clock that every process here shares, and that no sleep stops.
pub fn unix_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |t| t.as_millis() as u64)
}
pub fn say(what: &str, value: Value) {
    println!("{}", json!({ "at": unix_ms(), what: value }));
}
fn how(held: &Held) -> &'static str {
    match held.how() {
        Some(How::Direct) => "direct",
        Some(How::Relay) => "relay",
        None => "none",
    }
}
pub fn key(dir: &Path, file: &str) -> Result<Identity> {
    let seed = std::fs::read(dir.join(file))?;
    Ok(Identity::from_seed(seed.try_into().ok().context("a key")?))
}

pub fn prepare(dir: &Path) -> Result<()> {
    // Never one that is there: its files would be taken for this run's.
    std::fs::create_dir(dir)?;
    let mut roots = String::new();
    for name in RELAYS {
        let made = rcgen::generate_simple_self_signed(vec![name.into()])?;
        let put =
            |what: &str, bytes: &[u8]| std::fs::write(dir.join(format!("{name}.{what}")), bytes);
        put("der", made.cert.der())?;
        put("cert", made.cert.pem().as_bytes())?;
        roots += &made.cert.pem();
        put("key", made.signing_key.serialize_pem().as_bytes())?;
    }
    std::fs::write(dir.join(ROOTS), roots)?;
    for who in ["home"].into_iter().chain(CALLERS) {
        std::fs::write(dir.join(who), *Identity::generate().seed())?;
        let address = dir.join(format!("{who}.address"));
        std::fs::write(address, *Identity::generate().seed())?;
    }
    Ok(())
}

pub fn relay(dir: &Path, name: &str) -> Result<()> {
    let home = key(dir, "home")?;
    let config = serde_json::from_value(json!({
        "listen": "[::]:443",
        "url": format!("https://{name}"),
        "homes": [home.public_key_hex()],
        "tls": {
            "cert": dir.join(format!("{name}.cert")),
            "key": dir.join(format!("{name}.key")),
            "udp": "[::]:7842",
        },
    }))?;
    tokio::runtime::Runtime::new()?.block_on(async {
        meet::start(config).await?.wait().await;
        Ok(())
    })
}

/// Those of this case.
pub fn relays() -> &'static [&'static str] {
    &RELAYS[..var("LAB_RELAYS", 1)]
}
pub fn pass(home: &Identity, relay: &str, address: &str) -> Result<String> {
    let now = (unix_ms() / 1000) as i64;
    Pass::sign(home, relay, For::Line(address.into()), now)
}

/// To the first relay, so that it is in the recording of every network on the way.
pub fn in_the_clear() {
    // Nobody waits for a relay that is dead.
    spawn(|| {
        let said = std::net::TcpStream::connect((RELAYS[0], 443));
        let _ = said.and_then(|mut to| to.write_all(CLEAR.as_bytes()));
    });
}

pub fn at_relay(dir: &Path, id: &Identity, address: &str) -> Result<Line> {
    let line = Line::start(id, wire::setup(*key(dir, address)?.seed(), dir)?)?;
    let home = key(dir, "home")?;
    let relay = |name: &&str| {
        anyhow::Ok(Relay {
            url: format!("https://{name}"),
            pass: Some(pass(&home, name, &line.address())?),
        })
    };
    let relays = relays().iter().map(relay).collect::<Result<_>>()?;
    wire::set_relays(&line, relays)?;
    Ok(line)
}

/// The home. Its note is written once it is at the relay and knows its own
/// addresses, in one of the forms a caller could be given.
pub fn answer(dir: &Path) -> Result<()> {
    let id = key(dir, "home")?;
    in_the_clear();
    let mut callers = vec![];
    for who in CALLERS {
        callers.push(key(dir, who)?.public_key().to_bytes());
    }
    let line = at_relay(dir, &id, "home.address")?;
    let speaks = move |key: &[u8; 32]| wire::speaks(callers.contains(key));
    line.answer(Arc::new(speaks), |held: Held| {
        spawn(move || {
            wire::each(&held, |name, talk| {
                spawn(move || serve(&name, talk));
            })
        });
    })?;
    line.online(Duration::from_secs(20));
    // The address its router gives it comes with the first report of the
    // network, about when it is online.
    sleep(Duration::from_millis(1500));
    let note = var("LAB_NOTE", "full".to_string());
    let keep: Keep = match note.as_str() {
        "relay" => |_| false,
        "near" => |at| !public(at),
        _ => |_| true,
    };
    wire::write_note(dir, &id, &line, keep, note == "invented")?;
    // This one is killed: what happened on its side is written all along.
    loop {
        let story: Vec<String> = story().iter().map(Value::to_string).collect();
        std::fs::write(dir.join("home.story"), story.join("\n"))?;
        sleep(Duration::from_secs(1));
    }
}

fn serve(name: &str, mut talk: Stream) {
    let mut buf = vec![0; 1 << 16];
    match name {
        wire::INSIDE => {
            if let Ok(name) = wire::said_inside(&mut talk) {
                serve(&name, talk);
            }
        }
        "echo" => {
            while let Ok(n @ 1..) = talk.read(&mut buf) {
                if talk.write_all(&buf[..n]).is_err() {
                    return;
                }
            }
        }
        "sink" => while let Ok(1..) = talk.read(&mut buf) {},
        "source" => while talk.write_all(&buf).is_ok() {},
        // Paused: it takes nothing.
        "paused" => {
            while !talk.held().ended() {
                sleep(PING);
            }
        }
        // A model that thinks: it says a word, and the next one never comes.
        "slow" => {
            let _ = talk.write_all(&[1]);
            while !talk.held().ended() {
                sleep(PING);
            }
        }
        _ => {}
    }
}

fn public(at: &str) -> bool {
    match at.parse::<std::net::SocketAddr>().map(|a| a.ip()) {
        Ok(std::net::IpAddr::V4(ip)) => !ip.is_private(),
        Ok(std::net::IpAddr::V6(ip)) => !ip.is_unique_local(),
        Err(_) => true,
    }
}

/// Packets and bytes, both ways, of every real interface.
fn counted() -> (u64, u64) {
    let text = std::fs::read_to_string("/proc/self/net/dev").unwrap_or_default();
    let mut sum = (0, 0);
    for line in text.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        if name.trim() == "lo" {
            continue;
        }
        let n: Vec<u64> = rest
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect();
        sum.0 += n[1] + n[9];
        sum.1 += n[0] + n[8];
    }
    sum
}

/// What this computer sends and hears in so many seconds, as an hour of it.
pub fn count(secs: u64) {
    let from = counted();
    sleep(Duration::from_secs(secs));
    let to = counted();
    let hour = |n: u64| n * 3600 / secs;
    let (packets, bytes) = (hour(to.0 - from.0), hour(to.1 - from.1));
    say("idle", json!({ "packets": packets, "kb": bytes / 1000 }));
}

/// The computer that calls: it holds a line, calls again when it ends, and
/// says one byte every 50 ms to time the answers. `me` is one of `CALLERS`.
pub fn dial(dir: &Path, me: &str) -> Result<()> {
    let line = at_relay(dir, &key(dir, me)?, &format!("{me}.address"))?;
    line.online(Duration::from_secs(10));
    in_the_clear();
    let home = key(dir, "home")?.public_key().to_bytes();
    let to = loop {
        match wire::read_note(dir, &home)? {
            Some(to) => break to,
            None => sleep(Duration::from_millis(20)),
        }
    };
    let mut pings = std::fs::File::create(dir.join(format!("{me}.pings")))?;
    let until = Instant::now() + Duration::from_secs(var("LAB_SECS", 20));
    let idle: u64 = var("LAB_IDLE", 0);
    std::fs::write(dir.join(format!("{me}.calling")), unix_ms().to_string())?;
    let mut last = "none";
    while Instant::now() < until {
        let before = news(&line);
        let held = match line.dial(&to, CALL) {
            Ok(held) => held,
            Err(e) => {
                say("failed", json!(format!("{e:#}")));
                // As the agent waits: not when there is news.
                let again = Instant::now() + Duration::from_secs(1);
                while Instant::now() < again && before == news(&line) {
                    sleep(PING);
                }
                continue;
            }
        };
        say("line", json!(how(&held)));
        say("speaks", json!(wire::protocol(&held)));
        // A question to a model, as the recording would find it.
        if let Ok(mut talk) = open(&held, "sink", OPEN) {
            let _ = talk.write_all(WORD.as_bytes());
        }
        if idle > 0 {
            // Let the paths settle.
            sleep(Duration::from_secs(10));
            count(idle);
        } else {
            for _ in 0..var("LAB_OPEN", 0) {
                waits(&held);
            }
            talk(&held, until, &mut pings, &mut last)?;
        }
        if held.ended() {
            say("ended", json!(why(&held)));
        } else {
            held.end();
        }
        if idle > 0 {
            break;
        }
    }
    say("end", json!(last));
    for event in story() {
        println!("{event}");
    }
    line.close();
    Ok(())
}

/// A talk that waits for its next word, and says when it was told that none
/// comes.
fn waits(held: &Held) {
    let Ok(mut talk) = open(held, "slow", OPEN) else {
        return;
    };
    spawn(move || {
        let mut one = [0];
        let first = talk.read_exact(&mut one);
        let then = talk.read_exact(&mut one);
        say(
            "told",
            json!({ "heard": first.is_ok(), "error": then.is_err() }),
        );
    });
}

fn talk(
    held: &Held,
    until: Instant,
    pings: &mut std::fs::File,
    last: &mut &'static str,
) -> Result<()> {
    let Ok(mut talk) = open(held, "echo", OPEN) else {
        return Ok(());
    };
    let (sent, answers) = mpsc::channel::<u64>();
    let mut reads = talk.clone();
    let reader = spawn(move || {
        let mut one = [0];
        // What was said, and when it was answered.
        let mut all = vec![];
        let mut over = false;
        for sent in answers {
            over = over || reads.read_exact(&mut one).is_err();
            all.push((sent, (!over).then(unix_ms)));
        }
        all
    });
    let (stop, moved) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicU64::new(0)),
    );
    let every = Duration::from_millis(var("LAB_EVERY", 50));
    let (up, down) = (var("LAB_UP", 0), var("LAB_DOWN", 0));
    let (unread, untaken) = (var("LAB_UNREAD", 0), var("LAB_UNTAKEN", 0));
    let mut paused = vec![];
    let copying = Instant::now() + ALONE;
    let mut begun = up + down + unread + untaken == 0;
    while Instant::now() < until && !held.ended() {
        if !begun && Instant::now() > copying {
            begun = true;
            for name in std::iter::repeat_n("sink", up).chain(std::iter::repeat_n("source", down)) {
                copy(held.clone(), name, stop.clone(), moved.clone());
            }
            // Paused talks: this side does not read, or the home does not.
            // As many as the line permits.
            let all = std::iter::repeat_n("source", unread);
            for name in all.chain(std::iter::repeat_n("paused", untaken)) {
                let Ok(mut talk) = open(held, name, Duration::from_secs(1)) else {
                    break;
                };
                paused.push(talk.clone());
                if name == "paused" {
                    spawn(move || while talk.write_all(&[7; 1 << 16]).is_ok() {});
                }
            }
            if unread + untaken > 0 {
                say("paused", json!(paused.len()));
            }
            say("copying", json!(true));
        }
        let now = unix_ms();
        if talk.write_all(&[1]).is_err() || sent.send(now).is_err() {
            break;
        }
        match how(held) {
            "none" => {}
            way => *last = way,
        }
        sleep(every);
    }
    if up + down > 0 {
        let secs = copying.elapsed().as_secs_f64();
        say(
            "mbit",
            json!((moved.load(Relaxed) as f64 * 8e-6 / secs).round()),
        );
    }
    stop.store(true, Relaxed);
    // The last ones may still be answered.
    sleep(Duration::from_millis(300));
    if Instant::now() >= until {
        let _ = talk.shutdown(std::net::Shutdown::Both);
    }
    drop(sent);
    for (sent, answered) in reader.join().unwrap_or_default() {
        let answered = answered.map_or("-".into(), |at| at.to_string());
        writeln!(pings, "{sent} {answered}")?;
    }
    Ok(())
}

fn copy(held: Held, name: &'static str, stop: Arc<AtomicBool>, moved: Arc<AtomicU64>) {
    spawn(move || {
        let Ok(mut talk) = open(&held, name, OPEN) else {
            return;
        };
        let mut part = vec![7; 1 << 16];
        while !stop.load(Relaxed) {
            let n = if name == "sink" {
                talk.write_all(&part).map(|()| part.len())
            } else {
                talk.read(&mut part)
            };
            match n {
                Ok(n @ 1..) => moved.fetch_add(n as u64, Relaxed),
                _ => return,
            };
        }
    });
}
