//! What is tried, and how good it has to be.

use anyhow::{bail, Result};

#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Nothing,
    /// The relay's process is killed after so many seconds, and back after more.
    RelayDies(u64, u64),
    /// The caller goes to another network.
    Moves(u64),
    /// The caller's process stops, and goes on.
    Sleeps(u64, u64),
    /// It sleeps, and wakes behind another router.
    WakesElsewhere(u64, u64),
    HomeSleeps(u64, u64),
    /// The home loses power: its network is gone at that moment, and then its
    /// program. Nothing says goodbye.
    PowerLoss(u64),
    /// The home's program is killed and started again with the same key.
    HomeRestarts(u64),
}

/// The limits of a case. A number is in milliseconds.
#[derive(Clone, Copy, Default)]
pub struct Want {
    /// From the first call until the first answer.
    pub first: Option<u64>,
    /// From what happened until the first answer to something said after it.
    pub back: Option<u64>,
    /// How the line goes at the end.
    pub way: Option<&'static str>,
    /// 95 of 100 small messages beside a copy.
    pub beside: Option<u64>,
    /// The least the copies get, Mbit/s.
    pub mbit: Option<f64>,
    /// From what happened until every talk that waits has ended with an error.
    pub told: Option<u64>,
    /// The line never ends.
    pub holds: bool,
    /// The most packets of an idle line in an hour.
    pub packets: Option<u64>,
}

pub struct Case {
    pub name: String,
    pub home: &'static str,
    pub node: &'static str,
    pub v6: bool,
    /// The home's packets do not reach the caller directly.
    pub one_way: bool,
    pub then: Then,
    /// Of the caller's own link: one way delay ms, loss %, kbit/s.
    pub link: Option<(u32, f32, Option<u32>)>,
    pub env: Vec<(&'static str, String)>,
    /// Which side is agent 0.50: "home", "node" or neither.
    pub older: &'static str,
    pub want: Want,
}

fn case(name: impl Into<String>, home: &'static str, node: &'static str) -> Case {
    Case {
        name: name.into(),
        home,
        node,
        v6: false,
        one_way: false,
        then: Then::Nothing,
        link: None,
        env: vec![],
        older: "",
        want: Want {
            first: Some(4000),
            ..Want::default()
        },
    }
}
impl Case {
    fn v6(mut self) -> Self {
        self.v6 = true;
        self
    }
    fn one_way(mut self) -> Self {
        self.one_way = true;
        self
    }
    fn then(mut self, then: Then) -> Self {
        self.then = then;
        self
    }
    fn link(mut self, ms: u32, loss: f32, kbit: Option<u32>) -> Self {
        self.link = Some((ms, loss, kbit));
        self
    }
    fn env(mut self, k: &'static str, v: impl ToString) -> Self {
        self.env.push((k, v.to_string()));
        self
    }
    fn secs(self, secs: u64) -> Self {
        self.env("LAB_SECS", secs)
    }
    /// Its monotonic clock stands still while it sleeps, as a real one's does.
    fn still(self) -> Self {
        self.env("LD_PRELOAD", env!("STILL"))
    }
    fn older(mut self, side: &'static str) -> Self {
        self.older = side;
        self
    }
    fn first(mut self, ms: u64) -> Self {
        self.want.first = Some(ms);
        self
    }
    fn back(mut self, ms: u64) -> Self {
        self.want.back = Some(ms);
        self
    }
    fn way(mut self, way: &'static str) -> Self {
        self.want.way = Some(way);
        self
    }
    fn beside(mut self, ms: u64) -> Self {
        self.want.beside = Some(ms);
        self
    }
    fn mbit(mut self, least: f64) -> Self {
        self.want.mbit = Some(least);
        self
    }
    fn told(mut self, ms: u64) -> Self {
        self.want.told = Some(ms);
        self
    }
    fn holds(mut self) -> Self {
        self.want.holds = true;
        self
    }
}

/// A person opens the lid: this is how long they may wait.
const BACK: u64 = 2000;

/// The lid is closed for `long` seconds, where the monotonic clock stands.
fn lid(n: u64, long: u64) -> Case {
    case(format!("lid, same network {n}"), "home", "home")
        .then(Then::Sleeps(4 + n % 4, long))
        .still()
        .secs(30)
        .back(BACK)
}
fn elsewhere(n: u64, long: u64) -> Case {
    case(format!("lid, another network {n}"), "home", "home")
        .then(Then::WakesElsewhere(4 + n % 4, long))
        .still()
        .secs(30)
        .back(BACK)
}
/// The process stands and its clock goes on, as on Windows.
fn paused(n: u64, long: u64) -> Case {
    case(format!("pause, clock goes on {n}"), "home", "home")
        .then(Then::Sleeps(4 + n % 4, long))
        .secs(30 + long)
        .back(BACK)
}
fn power(n: u64, home: &'static str) -> Case {
    let way = if home == "hotel" {
        "by relay"
    } else {
        "direct"
    };
    case(
        format!("power loss while talks wait, {way} {n}"),
        home,
        "home",
    )
    .then(Then::PowerLoss(4 + n % 4))
    .env("LAB_OPEN", 3)
    .secs(28)
    .told(15_000)
}
fn one_way(note: &'static str) -> Case {
    case(format!("one way UDP, note {note}"), "public", "home")
        .env("LAB_NOTE", note)
        .one_way()
        .secs(25)
        .first(8000)
        .way("relay")
}
/// Copies beside a small talk, over a caller's link of 20 Mbit/s and a path
/// of 60 ms.
fn copy(what: &'static str, copies: u32) -> Case {
    case(format!("{copies} at once, {what}"), "home", "home")
        .link(20, 0.0, Some(20_000))
        .env(what, copies)
        .secs(20)
        // CUBIC fills the router's queue: 460, and 900 beside six. Wanted is
        // 100: core/src/net/line.rs, `bind`.
        .beside(if copies == 1 { 700 } else { 1500 })
        .mbit(12.0)
        .holds()
}
/// Where BBR3 gets stuck at a tenth.
fn fast(what: &'static str) -> Case {
    let mut fast = copy(what, 1)
        .link(10, 0.0, Some(200_000))
        .secs(12)
        .mbit(90.0);
    fast.name = format!("a fast link, {what}");
    fast
}
fn slow(what: &'static str) -> Case {
    let mut slow = copy(what, 1)
        .link(20, 0.0, Some(2_000))
        .beside(1500)
        .mbit(1.0);
    slow.name = format!("a slow link, {what}");
    slow
}
fn lossy(what: &'static str) -> Case {
    let mut lossy = copy(what, 1).link(10, 1.0, Some(50_000)).mbit(3.0);
    lossy.name = format!("1 of 100 lost, {what}");
    lossy
}
/// The relay lets a line send 20 Mbit/s, and what is over waits there.
fn relayed(what: &'static str) -> Case {
    let mut relayed = copy(what, 1).link(10, 0.0, None).one_way().beside(900);
    relayed.home = "public";
    relayed.want.way = Some("relay");
    relayed.name = format!("by relay, {what}");
    relayed
}
const UP: &str = "LAB_UP";
const DOWN: &str = "LAB_DOWN";

fn relay_gone(name: &str, home: &'static str, secs: u64, back: u64) -> Case {
    case(name, home, "home")
        .then(Then::RelayDies(8, secs))
        .secs(secs + 40)
        .back(back)
}
fn older(n: usize) -> Vec<Case> {
    let mut all = vec![];
    for side in ["home", "node"] {
        for home in ["home", "hotel"] {
            all.push(
                case(
                    format!("0.50 is the {side}, behind {home} {n}"),
                    home,
                    "home",
                )
                .older(side)
                .secs(40)
                .holds(),
            );
        }
        // The new side alone sees that the other is gone, or that it slept.
        all.push(power(n as u64, "home").older(side));
        if side == "home" {
            all.push(lid(n as u64, 15).older(side));
        }
    }
    for case in &mut all {
        if !case.name.starts_with("0.50") {
            case.name = format!("{}, 0.50 is the {}", case.name, case.older);
        }
    }
    all
}

const ROUTERS: [&str; 5] = ["public", "home", "strict", "double", "hotel"];

pub fn cases(what: &str) -> Result<Vec<Case>> {
    Ok(match what {
        // Two minutes: what a change of the line can break without anybody
        // seeing it.
        "short" => vec![
            case("two homes", "home", "home")
                .secs(12)
                .way("direct")
                .holds(),
            case("a strict router each", "strict", "strict")
                .secs(12)
                .way("relay")
                .holds(),
            one_way("full"),
            lid(0, 12),
            lid(1, 12),
            elsewhere(0, 12),
            elsewhere(1, 12),
            paused(0, 20),
            paused(1, 20),
            power(0, "home"),
            power(1, "hotel"),
            relay_gone("relay gone 20 s, direct", "home", 20, 1000).holds(),
            stalled(),
            copy(UP, 1),
            copy(DOWN, 1),
            fast(DOWN),
        ],
        "lid" => (0..20).map(|n| lid(n, 30)).collect(),
        "elsewhere" => (0..20).map(|n| elsewhere(n, 30)).collect(),
        "paused" => (0..20).map(|n| paused(n, 30)).collect(),
        "power" => (0..20)
            .map(|n| power(n, "home"))
            .chain((0..10).map(|n| power(n, "hotel")))
            .collect(),
        "oneway" => vec![
            one_way("full"),
            one_way("near"),
            one_way("relay"),
            // What the first call learned must not spoil the next one.
            {
                let mut slept = one_way("full").then(Then::Sleeps(12, 30)).still();
                slept.name = "one way UDP, after the lid".into();
                slept.secs(30).back(BACK)
            },
        ],
        "copy" => vec![
            copy(UP, 1),
            copy(UP, 6),
            copy(DOWN, 1),
            copy(DOWN, 6),
            slow(UP),
            fast(UP),
            fast(DOWN),
            lossy(UP),
            lossy(DOWN),
            relayed(UP),
            relayed(DOWN),
            stalled(),
        ],
        "relay" => vec![
            relay_gone("relay gone 20 s, direct", "home", 20, 1000).holds(),
            relay_gone("relay gone 20 s, by relay", "hotel", 20, 30_000),
            relay_gone("relay restarts, by relay", "hotel", 1, 12_000),
        ],
        "moves" => vec![
            // It does not sleep: iroh sees the new network, or the line ends.
            case("another network, awake, direct", "home", "home")
                .then(Then::Moves(8))
                .secs(30)
                .back(12_000),
            case("another network, awake, by relay", "hotel", "home")
                .then(Then::Moves(8))
                .secs(30)
                .back(12_000),
            case("the home slept 30 s", "home", "home")
                .then(Then::HomeSleeps(8, 30))
                .secs(60)
                .back(34_000),
            case("the home restarts", "home", "home")
                .then(Then::HomeRestarts(8))
                .secs(40)
                .back(14_000),
        ],
        "routers" => {
            let mut all = vec![];
            for home in ROUTERS {
                for node in ROUTERS {
                    let hard = |r: &str| matches!(r, "strict" | "double" | "hotel");
                    let one = case(format!("{home} called from {node}"), home, node);
                    let one = one.secs(12).holds();
                    all.push(if !hard(home) && !hard(node) {
                        one.way("direct")
                    } else {
                        one
                    });
                }
            }
            all
        }
        "six" => vec![
            case("v6, two homes", "home", "home")
                .v6()
                .secs(12)
                .way("direct"),
            case("v6, strict routers", "strict", "strict").v6().secs(12),
            case("v6 alone calls a home", "home", "only6").v6().secs(12),
        ],
        "older" => (0..3).flat_map(older).collect(),
        "idle" => ["home", "hotel"]
            .into_iter()
            .map(|home| {
                let mut idle = case(format!("idle, {home}"), home, "home")
                    .env("LAB_IDLE", 60)
                    .secs(75);
                idle.want.packets = Some(32_000);
                idle
            })
            .collect(),
        "long" => {
            let mut all = vec![];
            for one in [
                "lid",
                "elsewhere",
                "paused",
                "power",
                "oneway",
                "copy",
                "relay",
                "moves",
                "routers",
                "six",
                "idle",
            ] {
                all.extend(cases(one)?);
            }
            all
        }
        other => bail!("no such set: {other}"),
    })
}

/// Talks that nobody reads hold what the line may have unread. The others
/// slow down; the line must not be taken for dead.
fn stalled() -> Case {
    case("5 talks nobody reads", "home", "home")
        .env("LAB_STALLED", 5)
        .secs(30)
        .beside(100)
        .holds()
}
