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
use daedalus_core::meeting::{
    address::Address,
    pass::{For, Pass},
};
use daedalus_core::net::line::{Held, How, Line, Relay, Setup, Stream};
use serde_json::{json, Value};

/// The relay's name.
pub const NAME: &str = "relay.test";
/// The agent's own patience with a call (node/line.rs).
const CALL: Duration = Duration::from_secs(8);
const OPEN: Duration = Duration::from_secs(5);
const PING: Duration = Duration::from_millis(50);
/// The computers that call, as their files are named.
const CALLERS: [&str; 2] = ["node", "second"];
/// A small talk runs alone this long before the copies begin.
const ALONE: Duration = Duration::from_secs(5);

fn var<T: std::str::FromStr>(name: &str, or: T) -> T {
    let said = std::env::var(name).ok();
    said.and_then(|v| v.parse().ok()).unwrap_or(or)
}
/// The clock that every process here shares, and that no sleep stops.
pub fn unix_ms() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |t| t.as_millis() as u64)
}
fn say(what: &str, value: Value) {
    println!("{}", json!({ "at": unix_ms(), what: value }));
}
fn how(held: &Held) -> &'static str {
    match held.how() {
        Some(How::Direct) => "direct",
        Some(How::Relay) => "relay",
        None => "none",
    }
}
fn key(dir: &Path, file: &str) -> Result<Identity> {
    let seed = std::fs::read(dir.join(file))?;
    Ok(Identity::from_seed(seed.try_into().ok().context("a key")?))
}

pub fn prepare(dir: &Path) -> Result<()> {
    // Never one that is there: its files would be taken for this run's.
    std::fs::create_dir(dir)?;
    let made = rcgen::generate_simple_self_signed(vec![NAME.into()])?;
    std::fs::write(dir.join("ca.der"), made.cert.der())?;
    std::fs::write(dir.join("cert.pem"), made.cert.pem())?;
    std::fs::write(dir.join("key.pem"), made.signing_key.serialize_pem())?;
    for who in ["home"].into_iter().chain(CALLERS) {
        std::fs::write(dir.join(who), *Identity::generate().seed())?;
        let address = dir.join(format!("{who}.address"));
        std::fs::write(address, *Identity::generate().seed())?;
    }
    Ok(())
}

pub fn relay(dir: &Path) -> Result<()> {
    let home = key(dir, "home")?;
    let config = serde_json::from_value(json!({
        "listen": "[::]:443",
        "url": format!("https://{NAME}"),
        "homes": [home.public_key_hex()],
        "tls": { "cert": dir.join("cert.pem"), "key": dir.join("key.pem"), "udp": "[::]:7842" },
    }))?;
    tokio::runtime::Runtime::new()?.block_on(async {
        meet::start(config).await?.wait().await;
        Ok(())
    })
}

fn at_relay(dir: &Path, id: &Identity, address: &str) -> Result<Line> {
    let line = Line::start(
        id,
        Setup {
            address_key: *key(dir, address)?.seed(),
            port: Some(0),
            relays: vec![],
            roots: vec![std::fs::read(dir.join("ca.der"))?],
        },
    )?;
    let now = (unix_ms() / 1000) as i64;
    let pass = Pass::sign(&key(dir, "home")?, NAME, For::Line(line.address()), now)?;
    line.set_relay(&Relay {
        url: format!("https://{NAME}"),
        pass: Some(pass),
    })?;
    Ok(line)
}

/// The home. Its note is written once it is at the relay and knows its own
/// addresses, in one of the three forms a caller could be given.
pub fn answer(dir: &Path) -> Result<()> {
    let id = key(dir, "home")?;
    let mut callers = vec![];
    for who in CALLERS {
        callers.push(key(dir, who)?.public_key().to_bytes());
    }
    let line = at_relay(dir, &id, "home.address")?;
    line.answer(Arc::new(move |key| callers.contains(key)), |held: Held| {
        spawn(move || {
            let Ok(talks) = held.talks() else { return };
            while let Ok((name, talk)) = talks.recv() {
                spawn(move || serve(&name, talk));
            }
        });
    })?;
    line.online(Duration::from_secs(20));
    // The address its router gives it comes with the first report of the
    // network, about when it is online.
    sleep(Duration::from_millis(1500));
    let mut reach = line.reach();
    match var("LAB_NOTE", "full".to_string()).as_str() {
        "relay" => reach.direct.clear(),
        "near" => reach.direct.retain(|at| !public(at)),
        _ => {}
    }
    std::fs::write(dir.join("note.new"), Address::sign(&id, 1, reach)?)?;
    std::fs::rename(dir.join("note.new"), dir.join("note"))?;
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

/// The computer that calls: it holds a line, calls again when it ends, and
/// says one byte every 50 ms to time the answers. `me` is one of `CALLERS`.
pub fn dial(dir: &Path, me: &str) -> Result<()> {
    let line = at_relay(dir, &key(dir, me)?, &format!("{me}.address"))?;
    line.online(Duration::from_secs(10));
    let note = loop {
        match std::fs::read_to_string(dir.join("note")) {
            Ok(note) => break note,
            Err(_) => sleep(Duration::from_millis(20)),
        }
    };
    let home = key(dir, "home")?.public_key().to_bytes();
    let to = Address::open(&note, &home)?;
    let mut pings = std::fs::File::create(dir.join(format!("{me}.pings")))?;
    let until = Instant::now() + Duration::from_secs(var("LAB_SECS", 20));
    let idle: u64 = var("LAB_IDLE", 0);
    std::fs::write(dir.join(format!("{me}.calling")), unix_ms().to_string())?;
    let mut last = "none";
    while Instant::now() < until {
        let news = news(&line);
        let held = match line.dial(&to, CALL) {
            Ok(held) => held,
            Err(e) => {
                say("failed", json!(format!("{e:#}")));
                // As the agent waits: not when there is news.
                let again = Instant::now() + Duration::from_secs(1);
                while Instant::now() < again && news == self::news(&line) {
                    sleep(PING);
                }
                continue;
            }
        };
        say("line", json!(how(&held)));
        if idle > 0 {
            // Let the paths settle, then count what an idle line costs.
            sleep(Duration::from_secs(10));
            let from = counted();
            sleep(Duration::from_secs(idle));
            let to = counted();
            let hour = |n: u64| n * 3600 / idle;
            say(
                "idle",
                json!({ "packets": hour(to.0 - from.0), "kb": hour(to.1 - from.1) / 1000 }),
            );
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
    let Ok(mut talk) = held.open("slow", OPEN) else {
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
    let Ok(mut talk) = held.open("echo", OPEN) else {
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
                let Ok(mut talk) = held.open(name, Duration::from_secs(1)) else {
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
        let Ok(mut talk) = held.open(name, OPEN) else {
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

#[cfg(not(feature = "older"))]
fn news(line: &Line) -> u64 {
    line.news()
}
#[cfg(not(feature = "older"))]
fn why(held: &Held) -> String {
    held.why().map(|why| why.to_string()).unwrap_or_default()
}
#[cfg(not(feature = "older"))]
fn story() -> Vec<Value> {
    let all = daedalus_core::net::line::story().into_iter();
    all.map(|e| json!({ "at": e.at, "story": e.what, "of": e.line }))
        .collect()
}

#[cfg(feature = "older")]
fn news(_: &Line) -> u64 {
    0
}
#[cfg(feature = "older")]
fn why(_: &Held) -> String {
    "it did not say why".into()
}
#[cfg(feature = "older")]
fn story() -> Vec<Value> {
    vec![]
}
