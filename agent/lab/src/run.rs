//! Builds the networks of a case, runs its processes, and holds what they
//! said against the case's limits.

use std::fs::{read_to_string, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};
use patchbay::{Device, IpSupport, Lab, LinkCondition, LinkDirection, Nat, Router, RouterPreset};
use serde_json::{json, Value};

use crate::cases::{cases, Case, Then};
use crate::peer::{prepare, unix_ms, CLEAR, RELAYS, ROOTS, WORD};
use crate::wire::SPEAKS;

/// Runs the cases, one JSON object a line, then says how many were good.
pub fn run(sets: &[&str]) -> Result<()> {
    // They mostly wait, but each is six processes and networks.
    let at_once = std::env::var("LAB_AT_ONCE");
    let at_once = at_once.ok().and_then(|n| n.parse().ok()).unwrap_or(8);
    let mut all = vec![];
    for set in sets {
        all.extend(cases(set)?);
    }
    let count = all.len();
    let out = std::env::var("LAB_OUT").unwrap_or("/tmp/lab".into());
    let out = PathBuf::from(out).join(unix_ms().to_string());
    std::fs::create_dir_all(&out)?;
    println!("{}", json!({ "out": out }));
    ensure!(count > 0, "lab run <set>...");
    let (bad, again) = tokio::runtime::Runtime::new()?.block_on(async {
        let places = Arc::new(tokio::sync::Semaphore::new(at_once));
        let mut going = tokio::task::JoinSet::new();
        for (n, case) in all.into_iter().enumerate() {
            let (places, out) = (places.clone(), out.clone());
            going.spawn(async move {
                let _place = places.acquire_owned().await;
                let good = tried(&out, n, &case).await;
                (n, case, good)
            });
        }
        let mut broken = vec![];
        while let Some(tried) = going.join_next().await {
            let (n, case, good) = tried?;
            if !good {
                broken.push((n, case));
            }
        }
        // Beside the others a busy computer breaks limits too. Alone, once
        // more, it is the line. The older one is there to break them.
        if std::env::var_os("LAB_BEFORE").is_some() {
            return Ok((broken.len(), 0));
        }
        let mut bad = 0;
        for (n, case) in &broken {
            bad += usize::from(!tried(&out, count + n, case).await);
        }
        anyhow::Ok((bad, broken.len()))
    })?;
    println!(
        "{}",
        json!({ "cases": count, "tried again": again, "bad": bad })
    );
    ensure!(bad == 0, "{bad} of {count} broke a limit");
    Ok(())
}

/// Runs one case and says how it went: whether it kept its limits.
async fn tried(out: &Path, n: usize, case: &Case) -> bool {
    let (told, broken) = match one(out, n, case).await {
        Ok(told) => judged(case, &told),
        Err(e) => (json!({}), vec![format!("{e:#}")]),
    };
    println!(
        "{}",
        json!({ "case": case.name, "is": told, "broken": broken })
    );
    broken.is_empty()
}

/// What a case left behind.
struct Told {
    dir: PathBuf,
    calling: u64,
    /// When the thing happened that the case is about.
    event: Option<u64>,
    said: Vec<Value>,
    /// The same of the second computer, where there is one.
    second: Option<Vec<Value>>,
    /// Each small message: when it was said, and when answered.
    pings: Vec<(u64, Option<u64>)>,
    /// Of each network: whether what was said in the clear is in there, and the word.
    recordings: Vec<(&'static str, bool, bool)>,
}
impl Told {
    fn all<'a>(&'a self, what: &'a str) -> impl Iterator<Item = (u64, &'a Value)> {
        self.said
            .iter()
            .filter_map(move |v| Some((v["at"].as_u64()?, v.get(what)?)))
    }
    fn answered_since(&self, since: u64) -> Option<u64> {
        let after = self.pings.iter().filter(|(sent, _)| *sent >= since);
        let first = after.filter_map(|(_, answered)| *answered).min()?;
        Some(first - since)
    }
}

fn judged(case: &Case, told: &Told) -> (Value, Vec<String>) {
    let want = &case.want;
    let mut broken = vec![];
    let mut is = json!({});
    let mut most = |what: &str, is_now: Option<u64>, most: Option<u64>| {
        is[what] = json!(is_now);
        match (is_now, most) {
            (_, None) => {}
            (Some(is), Some(most)) if is <= most => {}
            (Some(is), Some(most)) => broken.push(format!("{what}: {is}, not {most}")),
            (None, Some(_)) => broken.push(format!("{what}: never")),
        }
    };
    let idle = told.all("idle").next().map(|(_, idle)| idle.clone());
    if let Some(idle) = &idle {
        most("packets", idle["packets"].as_u64(), want.packets);
    } else {
        most("first", told.answered_since(told.calling), want.first);
    }
    if let (Some(event), Some(_)) = (told.event, want.back) {
        most("back", told.answered_since(event), want.back);
    }
    if let (Some(event), Some(_)) = (told.event, want.told) {
        let open = case.env.iter().find(|(k, _)| *k == "LAB_OPEN");
        let open: usize = open.and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
        let ends: Vec<u64> = told
            .all("told")
            .filter(|(_, t)| t["heard"] == true && t["error"] == true)
            .map(|(at, _)| at.saturating_sub(event))
            .collect();
        let last = ends.iter().max().copied().filter(|_| ends.len() == open);
        most("told", last, want.told);
    }
    if let Some((copying, _)) = told.all("copying").next() {
        // The first second is the copies' own start.
        let beside = told.pings.iter().filter(|(sent, _)| *sent > copying + 1000);
        let mut took: Vec<u64> = beside
            .map(|(sent, at)| at.map_or(u64::MAX, |at| at - sent))
            .collect();
        took.sort_unstable();
        let at = |q: usize| took.get((took.len() * q / 100).min(took.len().max(1) - 1));
        most("beside", at(95).copied(), want.beside);
        is["median"] = json!(at(50));
        // `null`: one was still on its way at the end.
        is["worst"] = json!(took.last().filter(|ms| **ms != u64::MAX));
    }
    if let Some((_, paused)) = told.all("paused").next() {
        is["paused"] = paused.clone();
        if paused.as_u64() < want.paused {
            broken.push(format!("paused: {paused}, not {:?}", want.paused));
        }
    }
    is["read on the way"] = told
        .recordings
        .iter()
        .map(|(at, _, word)| json!([at, word]))
        .collect();
    for (at, clear, word) in &told.recordings {
        if !clear {
            broken.push(format!(
                "the recording at the {at} misses what went in the clear"
            ));
        }
        if *word {
            broken.push(format!("what was said is in the recording at the {at}"));
        }
    }
    let goes: Vec<_> = told.all("goes").map(|(_, way)| way.clone()).collect();
    if case.phone {
        is["goes"] = json!(goes);
        // Once back it stays.
        let gone = |(at, way): &(u64, &Value)| Some(*at) >= told.event && *way == "none";
        if told.event.is_some() && told.all("goes").filter(gone).count() > 1 {
            broken.push("the link came back and went again".into());
        }
    }
    let way = told.all("end").next().map(|(_, way)| way.clone());
    if let Some(want) = want.way.filter(|want| way != Some(json!(want))) {
        broken.push(format!(
            "it goes {}, not {want}",
            way.clone().unwrap_or_default()
        ));
    }
    let lines = |said: &[Value]| said.iter().filter(|v| v.get("line").is_some()).count();
    is["lines"] = json!(lines(&told.said));
    if let Some(second) = &told.second {
        is["lines of the second"] = json!(lines(second));
    }
    for said in [Some(&told.said), told.second.as_ref()]
        .into_iter()
        .flatten()
    {
        let over = said.iter().any(|v| v.get("ended").is_some());
        if want.holds && (over || lines(said) != 1) {
            broken.push(format!("{} lines, not one that holds", lines(said)));
        }
    }
    is["way"] = json!(way);
    // The best that both know, on every line of the case.
    let old = !case.older.is_empty() || std::env::var_os("LAB_BEFORE").is_some();
    let best = if old { &*OLDER_SPEAKS } else { SPEAKS };
    if let Some((_, other)) = told.all("speaks").find(|(_, one)| *one != best) {
        broken.push(format!("it speaks {other}, not {best}"));
    }
    is["ended"] = json!(told.all("ended").map(|(_, why)| why).collect::<Vec<_>>());
    if let Some((_, mbit)) = told.all("mbit").next() {
        is["mbit"] = mbit.clone();
    }
    if let Some(least) = want
        .mbit
        .filter(|least| is["mbit"].as_f64().is_none_or(|is| is < *least))
    {
        broken.push(format!("mbit: {}, not {least}", is["mbit"]));
    }
    if let Some(idle) = idle {
        is["kb"] = idle["kb"].clone();
    }
    is["at"] = json!(told.dir.file_name().map(|name| name.to_string_lossy()));
    (is, broken)
}

async fn router(lab: &Lab, name: &str, kind: &str, v6: bool) -> Result<Router> {
    let ip = if v6 {
        IpSupport::DualStack
    } else {
        IpSupport::V4Only
    };
    let build = lab.add_router(name);
    let router = match kind {
        "public" => build.preset(RouterPreset::Public).ip_support(ip),
        "home" => build.preset(RouterPreset::Home).ip_support(ip),
        "strict" => build
            .preset(RouterPreset::Home)
            .nat(Nat::Strict)
            .ip_support(ip),
        "hotel" => build.preset(RouterPreset::Hotel).ip_support(ip),
        "only6" => build.preset(RouterPreset::IspV6),
        "double" => {
            let isp = lab.add_router(&format!("{name}-isp"));
            let isp = isp.preset(RouterPreset::IspCgnat).ip_support(ip);
            build
                .upstream(isp.build().await?.id())
                .nat(Nat::Moderate)
                .ip_support(ip)
        }
        other => bail!("no such router: {other}"),
    };
    router.build().await
}

static OLDER_SPEAKS: LazyLock<String> = LazyLock::new(|| {
    let said = older().and_then(|it| Ok(Command::new(it).arg("speaks").output()?.stdout));
    String::from_utf8_lossy(&said.unwrap_or_default())
        .trim()
        .into()
});

/// The same program built with the line of an older agent (`lab.sh older`).
fn older() -> Result<PathBuf> {
    let at = std::env::var("LAB_OLDER").context("LAB_OLDER names no program")?;
    Ok(at.into())
}

fn child(at: &Device, what: &str, dir: &Path, case: &Case) -> Result<Child> {
    let side = match what {
        "answer" | "keeps" => "home",
        "dial" | "dial2" | "phone" => "node",
        _ => "",
    };
    let before = std::env::var("LAB_BEFORE").is_ok();
    // No home of before opens an app for a phone: nix/tests/first-minutes has a real one.
    let before = before && what != "keeps";
    let program = if !side.is_empty() && (before || case.older == side) {
        older()?
    } else {
        std::env::current_exe()?
    };
    let to = |end: &str| {
        let file = dir.join(format!("{what}.{end}"));
        OpenOptions::new().create(true).append(true).open(file)
    };
    let mut command = Command::new(program);
    command.arg(what).arg(dir).stdin(Stdio::null());
    command.stdout(to("out")?).stderr(to("err")?);
    command.envs(case.env.iter().map(|(k, v)| (*k, v.as_str())));
    command.env("DAEDALUS_RELAY_ROOTS", dir.join(ROOTS));
    at.spawn_command_sync(command)
}

/// Everything that goes in and out of this computer, as anybody on its network sees it.
fn recorded(at: &Device, name: &str, dir: &Path) -> Result<Child> {
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("record").arg(dir.join(format!("{name}.pcap")));
    at.spawn_command_sync(command)
}

fn signal(child: &Child, signal: i32) {
    unsafe { libc::kill(child.id() as i32, signal) };
}

/// From now on the computer loses these packets.
fn dropped(at: &Device, way: &str, packets: &str) -> Result<()> {
    for rule in [
        "add table inet lab".to_string(),
        format!("add chain inet lab {way} {{ type filter hook {way} priority 0; }}"),
        format!("add rule inet lab {way} {packets} drop"),
    ] {
        let mut nft = Command::new("nft");
        nft.arg(rule);
        ensure!(at.spawn_command_sync(nft)?.wait()?.success(), "nft");
    }
    Ok(())
}

/// Where a computer goes: a cafe. A phone: its own network.
async fn away(lab: &Lab, case: &Case, nodes: &Router) -> Result<Router> {
    match case.phone {
        true => Ok(nodes.clone()),
        false => router(lab, "cafe", "home", case.v6).await,
    }
}

async fn one(out: &Path, n: usize, case: &Case) -> Result<Told> {
    let short = case.name.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let dir = out.join(format!("{n}-{short}"));
    prepare(&dir)?;
    // Root of a container without any right on the computer (lab.sh).
    let lab = Lab::builder().allow_real_root().build().await?;
    let cloud = lab
        .add_router("cloud")
        .preset(RouterPreset::Public)
        .ip_support(IpSupport::DualStack)
        .build()
        .await?;
    let dns = lab.dns_server()?;
    let two = case.env.iter().any(|(k, _)| *k == "LAB_RELAYS");
    let mut relays = vec![];
    for (what, name) in ["relay", "relay2"]
        .into_iter()
        .zip(RELAYS)
        .take(1 + usize::from(two))
    {
        let at = lab.add_device(what).uplink(cloud.id()).build().await?;
        dns.set_host(name, at.ip().context("the relay's address")?.into())?;
        if case.v6 {
            dns.set_host(name, at.ip6().context("its v6")?.into())?;
        }
        relays.push((what, at));
    }
    let at_relay = &relays[0].1;
    let homes = router(&lab, "homes", case.home, case.v6).await?;
    let nodes = router(&lab, "nodes", case.node, case.v6).await?;
    let home = lab.add_device("home").uplink(homes.id()).build().await?;
    // A phone starts at home and goes away with `then`.
    let first = if case.phone { &homes } else { &nodes };
    let node = lab.add_device("node").uplink(first.id()).build().await?;
    let link = |ms, loss, kbit| {
        let mut link = LinkCondition::default();
        (link.latency_ms, link.loss_pct, link.rate_kbit) = (ms, loss, kbit);
        link
    };
    let (home_link, node_link) = (
        home.default_iface().context("a link")?,
        node.default_iface().context("a link")?,
    );
    let both = LinkDirection::Both;
    home_link.set_condition(link(10, 0.0, None), both).await?;
    let (ms, loss, kbit) = case.link.unwrap_or((10, 0.0, None));
    node_link.set_condition(link(ms, loss, kbit), both).await?;
    if case.one_way {
        // Of the home's packets only what the relay carries arrives.
        let from = home.ip().context("the home's address")?;
        let packets = format!("ip saddr {from} udp dport 1-65535");
        dropped(&node, "input", &packets)?;
    }
    if let Some((_, second)) = relays.get(1) {
        // Further away, so everybody is at the first while it lives.
        let iface = second.default_iface().context("a link")?;
        iface.set_condition(link(60, 0.0, None), both).await?;
    }
    let mut relay = child(at_relay, "relay", &dir, case)?;
    let mut others = vec![];
    for (what, at) in &relays[1..] {
        others.push(child(at, what, &dir, case)?);
    }
    if case.dead_relay {
        relay.kill()?;
        dropped(at_relay, "input", "")?;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut records = vec![];
    if case.recorded {
        for (at, name) in [(&home, "home"), (&node, "node"), (at_relay, "relay")] {
            records.push(recorded(at, name, &dir)?);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let home_ip = home.ip().context("the home's address")?;
    std::fs::write(dir.join("home.ip"), home_ip.to_string())?;
    let (answer, dial) = match case.phone {
        true => ("keeps", "phone"),
        false => ("answer", "dial"),
    };
    let mut answers = child(&home, answer, &dir, case)?;
    let mut dials = child(&node, dial, &dir, case)?;
    let mut second = None;
    if case.second {
        let at = lab.add_device("second").uplink(nodes.id()).build().await?;
        second = Some(child(&at, "dial2", &dir, case)?);
    }
    let waited = Instant::now();
    let calling = loop {
        let at = read_to_string(dir.join("node.calling")).ok();
        if let Some(at) = at.and_then(|at| at.parse().ok()) {
            break at;
        }
        if waited.elapsed() > Duration::from_secs(40) {
            bail!("it never called: {}", dir.display());
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    let secs = |s| tokio::time::sleep(Duration::from_secs(s));
    let mut event = None;
    match case.then {
        Then::Nothing => {}
        Then::RelayDies(at, again) => {
            secs(at).await;
            relay.kill()?;
            relay.wait()?;
            event = Some(unix_ms());
            secs(again).await;
            relay = child(at_relay, "relay", &dir, case)?;
        }
        Then::FirstRelayDies(at) => {
            secs(at).await;
            event = Some(unix_ms());
            dropped(at_relay, "input", "")?;
            relay.kill()?;
        }
        Then::Moves(at) => {
            let away = away(&lab, case, &nodes).await?;
            secs(at).await;
            node_link.replug(away.id()).await?;
            event = Some(unix_ms());
        }
        Then::Sleeps(at, long) | Then::WakesElsewhere(at, long) => {
            secs(at).await;
            signal(&dials, libc::SIGSTOP);
            if matches!(case.then, Then::WakesElsewhere(..)) {
                let away = away(&lab, case, &nodes).await?;
                node_link.replug(away.id()).await?;
            }
            secs(long).await;
            event = Some(unix_ms());
            signal(&dials, libc::SIGCONT);
        }
        Then::HomeSleeps(at, long) => {
            secs(at).await;
            event = Some(unix_ms());
            signal(&answers, libc::SIGSTOP);
            secs(long).await;
            signal(&answers, libc::SIGCONT);
        }
        Then::HomeStalls(ms) | Then::NodeStalls(ms) => {
            let stalls = match case.then {
                Then::HomeStalls(_) => &answers,
                _ => &dials,
            };
            for _ in 0..3 {
                secs(8).await;
                signal(stalls, libc::SIGSTOP);
                tokio::time::sleep(Duration::from_millis(ms)).await;
                event = Some(unix_ms());
                signal(stalls, libc::SIGCONT);
            }
        }
        Then::Mute(at) | Then::Deaf(at) => {
            secs(at).await;
            event = Some(unix_ms());
            let mute = matches!(case.then, Then::Mute(_));
            dropped(&node, if mute { "output" } else { "input" }, "")?;
        }
        Then::PowerLoss(at) => {
            secs(at).await;
            event = Some(unix_ms());
            home_link.link_down().await?;
            answers.kill()?;
        }
        Then::HomeRestarts(at) => {
            secs(at).await;
            event = Some(unix_ms());
            answers.kill()?;
            answers.wait()?;
            answers = child(&home, answer, &dir, case)?;
        }
    }
    while dials.try_wait()?.is_none() {
        if waited.elapsed() > Duration::from_secs(300) {
            dials.kill()?;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    if let Some(second) = &mut second {
        second.wait()?;
    }
    for one in [&mut relay, &mut answers].into_iter().chain(&mut others) {
        let _ = one.kill();
        let _ = one.wait();
    }
    let mut recordings = vec![];
    for (mut one, name) in records.into_iter().zip(["home", "node", "relay"]) {
        one.kill()?;
        one.wait()?;
        let bytes = std::fs::read(dir.join(format!("{name}.pcap")))?;
        let holds = |what: &str| bytes.windows(what.len()).any(|w| w == what.as_bytes());
        recordings.push((name, holds(CLEAR), holds(WORD)));
    }
    let lines = |file: &str| read_to_string(dir.join(file)).unwrap_or_default();
    let said = |file: &str| -> Vec<Value> {
        let said = lines(file);
        let said = said.lines().filter_map(|l| serde_json::from_str(l).ok());
        said.collect()
    };
    let pings = lines("node.pings");
    let pings = pings.lines().filter_map(|line| {
        let (sent, answered) = line.split_once(' ')?;
        Some((sent.parse().ok()?, answered.parse().ok()))
    });
    Ok(Told {
        calling,
        event,
        said: said(&format!("{dial}.out")),
        second: second.map(|_| said("dial2.out")),
        pings: pings.collect(),
        recordings,
        dir: dir.clone(),
    })
}
