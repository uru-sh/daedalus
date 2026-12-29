//! What is tried, and how good it has to be.

use anyhow::{bail, Result};

#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Nothing,
    /// The relay's process is killed after so many seconds, and back after more.
    RelayDies(u64, u64),
    /// The first of two relays loses power, and stays away.
    FirstRelayDies(u64),
    /// The caller goes to another network.
    Moves(u64),
    /// The caller's process stops, and goes on.
    Sleeps(u64, u64),
    /// It sleeps, and wakes behind another router.
    WakesElsewhere(u64, u64),
    HomeSleeps(u64, u64),
    /// The home's program stands still for so many ms, three times. The
    /// computer is awake: it is only too busy to run it.
    HomeStalls(u64),
    /// The same of the caller's.
    NodeStalls(u64),
    /// Nothing the caller sends leaves it any more, and it still hears.
    Mute(u64),
    /// Nothing reaches the caller any more, and it is still heard.
    Deaf(u64),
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
    /// The least talks that are paused.
    pub paused: Option<u64>,
    /// From what happened until every talk that waits has ended with an error.
    pub told: Option<u64>,
    /// No line ever ends.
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
    /// A second computer holds a line to the home too.
    pub second: bool,
    /// The home has two relays, and the first never answers anybody.
    pub dead_relay: bool,
    /// The caller is a phone. It starts on its home's network, and `node` is the one it
    /// goes to.
    pub phone: bool,
    /// Every network is recorded, and nothing that was said may be in there.
    pub recorded: bool,
    pub then: Then,
    /// Of the caller's own link: one way delay ms, loss %, kbit/s.
    pub link: Option<(u32, f32, Option<u32>)>,
    pub env: Vec<(&'static str, String)>,
    /// Which side is the agent of before: "home", "node" or neither.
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
        second: false,
        dead_relay: false,
        phone: false,
        recorded: false,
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
    fn phone(mut self) -> Self {
        self.phone = true;
        self
    }
    fn recorded(mut self) -> Self {
        self.recorded = true;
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
/// Nobody slept, so nobody is hung up on. Quiet, a line has nothing but its
/// beat; busy, a talk waits for its next word besides.
fn stalls(then: Then, ms: u64, quiet: bool) -> Case {
    let who = match then {
        Then::HomeStalls(_) => "home",
        _ => "computer",
    };
    let line = if quiet { "a quiet line" } else { "a busy line" };
    let mut case = case(format!("the {who} stalls {ms} ms, {line}"), "home", "home")
        .then(then)
        .env("LAB_OPEN", 1)
        .env("LAB_EVERY", if quiet { 1500 } else { 50 })
        .secs(3 * (8 + ms / 1000) + 12)
        .back(BACK)
        .holds();
    case.second = who == "home";
    case
}
fn home_stalls(ms: u64, quiet: bool) -> Case {
    stalls(Then::HomeStalls(ms), ms, quiet)
}
fn node_stalls(ms: u64, quiet: bool) -> Case {
    stalls(Then::NodeStalls(ms), ms, quiet)
}
/// Dead one way only, alone or beside a copy to the caller. Each side has to
/// see it: iroh's own limit is 8 s.
fn half_dead(then: Then, copies: u32) -> Case {
    let how = match then {
        Then::Mute(_) => "is heard no more",
        _ => "hears nothing more",
    };
    let beside = if copies > 0 { ", beside a copy" } else { "" };
    case(format!("the computer {how}{beside}"), "home", "home")
        .then(then)
        .env(DOWN, copies)
        .env("LAB_OPEN", 1)
        .secs(40)
        .told(20_000)
}
/// Talks nobody reads. They keep what they hold, and the line goes on.
fn paused_talks(env: &'static str, n: u32) -> Case {
    let who = match env {
        UNREAD => "computer",
        _ => "home",
    };
    let mut case = case(format!("{n} talks the {who} does not read"), "home", "home")
        .env(env, n)
        .secs(20)
        .beside(100)
        .holds();
    // iroh gives the place of a talk that is over back by eights.
    case.want.paused = Some(u64::from(n).min(56));
    case
}
/// An upload over a weak hotspot, where a beat waits behind it on the way.
fn weak(what: &'static str, kbit: u32) -> Case {
    let mut weak = relayed(what).link(20, 0.0, Some(kbit)).secs(40);
    (weak.want.beside, weak.want.mbit) = (None, None);
    weak.name = format!("{kbit} kbit/s by relay, {what}");
    weak
}
/// Copies beside a small talk, over a caller's link of 20 Mbit/s and a path
/// of 60 ms.
fn copy(what: &'static str, copies: u32) -> Case {
    case(format!("{copies} at once, {what}"), "home", "home")
        .link(20, 0.0, Some(20_000))
        .env(what, copies)
        .secs(20)
        // CUBIC fills the router's queue: 460, and 900 beside six. Wanted is
        // 100: core/src/net/line/end.rs, `bind`.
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
const UNREAD: &str = "LAB_UNREAD";
const UNTAKEN: &str = "LAB_UNTAKEN";

fn relay_gone(name: &str, home: &'static str, secs: u64, back: u64) -> Case {
    case(name, home, "home")
        .then(Then::RelayDies(8, secs))
        .secs(secs + 40)
        .back(back)
}
/// A way of a kind that no computer knows stands first in the home's note.
fn invented(home: &'static str, way: &'static str) -> Case {
    case(format!("a way nobody knows, {way}"), home, home)
        .env("LAB_NOTE", "invented")
        .secs(12)
        .way(way)
        .holds()
}
/// Behind routers that need a relay, and the first of two is no help.
fn two_relays(then: Then) -> Case {
    let dies = then != Then::Nothing;
    let what = if dies { "dies" } else { "is dead" };
    let mut case = case(
        format!("the first of two relays {what}"),
        "strict",
        "strict",
    )
    .then(then)
    .env("LAB_RELAYS", 2)
    .secs(if dies { 45 } else { 15 })
    .way("relay");
    case.dead_relay = !dies;
    if dies {
        case.back(BY_THE_OTHER)
    } else {
        case.holds()
    }
}
/// 17 s here: the line ends 8 s after the last word, and iroh asks a
/// relay every 15 s whether it is there, so the home may come to the other later.
const BY_THE_OTHER: u64 = 20_000;
fn older(n: usize) -> Vec<Case> {
    let mut all = vec![];
    for side in ["home", "node"] {
        for home in ["home", "hotel"] {
            all.push(
                case(
                    format!("the older is the {side}, behind {home} {n}"),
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
            // An older home does not hang up by itself at once.
            let mut mute = half_dead(Then::Mute(8), 1).older(side).secs(60);
            mute.want.told = Some(45_000);
            all.push(mute);
        } else {
            all.push(home_stalls(5000, n % 2 == 1).older(side));
            all.push(home_stalls(7000, n % 2 == 1).older(side));
        }
    }
    for case in &mut all {
        if !case.name.starts_with("the older") {
            case.name = format!("{}, the older is the {}", case.name, case.older);
        }
    }
    all
}

/// The home has no domain and nothing is forwarded to it. The phone leaves its Wi-Fi
/// for mobile data while the app is open, or in a pocket.
fn phone(home: &'static str, mobile: &'static str, then: Then) -> Case {
    let what = match then {
        Then::Moves(_) => "leaves home",
        _ => "wakes elsewhere",
    };
    let back = if matches!(then, Then::Moves(_)) {
        AWAY
    } else {
        BACK
    };
    let mut phone = case(
        format!("a phone {what}, {home} from {mobile}"),
        home,
        mobile,
    )
    .phone()
    .recorded()
    .then(then)
    .secs(40)
    .back(back);
    if matches!(then, Then::WakesElsewhere(..)) {
        phone = phone.still();
    }
    // Both turn away whoever they did not call: only the relay is left.
    if home == "hotel" || mobile == "hotel" {
        phone = phone.way("relay");
    }
    phone
}
/// It has to see that its last network is gone, and to call.
const AWAY: u64 = 10_000;
fn phones() -> Vec<Case> {
    let mut all = vec![];
    for (home, mobile) in [
        ("home", "strict"),
        ("strict", "double"),
        ("hotel", "strict"),
    ] {
        all.push(phone(home, mobile, Then::Moves(8)));
        all.push(phone(home, mobile, Then::WakesElsewhere(8, 20)));
    }
    all
}
/// What a phone sends that only lies there with the app open.
fn phone_idles(home: &'static str, away: bool) -> Case {
    let where_ = if away { "away" } else { "at home" };
    let mut idle = case(format!("a phone idles {where_}"), home, "strict")
        .phone()
        .recorded()
        .env("LAB_IDLE", 120);
    if away {
        idle = idle
            .then(Then::Moves(5))
            .env("LAB_SETTLES", 40)
            .way("relay");
    }
    // iroh looks after each path every 5 s at least. The app of before took 3500, with
    // no path to look after.
    idle.want.packets = Some(12_000);
    idle
}
/// A question to a model of another computer, in the recording of every network.
fn question(home: &'static str) -> Case {
    case(format!("a question, {home}"), home, "home")
        .recorded()
        .secs(8)
        .holds()
}

const ROUTERS: [&str; 5] = ["public", "home", "strict", "double", "hotel"];

pub fn cases(what: &str) -> Result<Vec<Case>> {
    Ok(match what {
        // Five minutes, four at once: what a change of the line can break without anybody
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
            invented("home", "direct"),
            two_relays(Then::Nothing),
            two_relays(Then::FirstRelayDies(8)),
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
            home_stalls(5000, false),
            home_stalls(7000, true),
            node_stalls(7000, false),
            half_dead(Then::Mute(8), 1),
            half_dead(Then::Deaf(8), 0),
            weak(UP, 300),
            paused_talks(UNREAD, 64),
            paused_talks(UNTAKEN, 64),
            copy(UP, 1),
            copy(DOWN, 1),
            phone("home", "strict", Then::Moves(8)),
            phone("hotel", "strict", Then::WakesElsewhere(8, 12)),
            question("home"),
            question("hotel"),
        ],
        "grow" => vec![
            invented("home", "direct"),
            invented("strict", "relay"),
            two_relays(Then::Nothing),
            two_relays(Then::FirstRelayDies(8)),
        ],
        "stall" => {
            let mut all = vec![];
            for ms in [3000, 5000, 7000] {
                for quiet in [false, true] {
                    all.push(home_stalls(ms, quiet));
                    all.push(node_stalls(ms, quiet));
                }
            }
            all
        }
        "fast" => vec![fast(UP), fast(DOWN)],
        "half" => (0..2)
            .flat_map(|copies| [Then::Mute(8), Then::Deaf(8)].map(|then| half_dead(then, copies)))
            .collect(),
        "upload" => (0..20)
            .map(|n| {
                let mut upload = weak(UP, 300);
                upload.name = format!("{} {n}", upload.name);
                upload
            })
            .collect(),
        "weak" => vec![
            weak(UP, 300),
            weak(UP, 500),
            weak(UP, 1000),
            weak(DOWN, 300),
            weak(DOWN, 1000),
        ],
        "talks" => {
            let mut all = vec![];
            for n in [7, 50, 64] {
                all.push(paused_talks(UNREAD, n));
                all.push(paused_talks(UNTAKEN, n));
            }
            let mut both = fast(DOWN).env(UNREAD, 50).secs(20);
            both.name = "a fast copy beside 50 talks nobody reads".into();
            all.push(both);
            all
        }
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
            lossy(UP),
            lossy(DOWN),
            relayed(UP),
            relayed(DOWN),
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
        "phone" => phones(),
        "clear" => vec![question("home"), question("hotel")],
        "older" => {
            let mut all: Vec<_> = (0..3).flat_map(older).collect();
            for side in ["home", "node"] {
                all.push(question("home").older(side));
            }
            // The app of before only has its link, and keeps it.
            let mut before = case("a phone of before at home", "home", "strict").phone();
            before = before.older("node").secs(20).way("address");
            all.push(before);
            all
        }
        "phone-idle" => vec![phone_idles("home", false), phone_idles("hotel", true)],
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
                "stall",
                "half",
                "upload",
                "weak",
                "talks",
                "oneway",
                "copy",
                "fast",
                "relay",
                "grow",
                "moves",
                "routers",
                "six",
                "idle",
                "phone",
                "clear",
                "phone-idle",
            ] {
                all.extend(cases(one)?);
            }
            all
        }
        other => bail!("no such set: {other}"),
    })
}
