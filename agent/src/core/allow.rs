//! `allow`: which of its offers (folders/src/offers.rs) this machine lets
//! Daedalus use, in its own config.toml.
//!
//! **Joining gives nothing.** `install` writes `allow = []`, and the
//! machine's owner names what may be used, on the machine: in the app under
//! This computer, or with `daedalus-agent allow on NAME`. The server decides a
//! machine's policy and sends it commands (node/link.rs); this list bounds
//! both, and nothing on the link can write it, so a server that goes wrong
//! reaches no further than the list.
//!
//! ```toml
//! allow = ["state", "claude-sessions"]
//! allow_version = 3
//! ```
//!
//! | offer             | what it lets the server have here                                  |
//! |-------------------|--------------------------------------------------------------------|
//! | `state`           | how the machine is: its status document, telemetry, processor and memory |
//! | `inventory`       | what it has set up, asked when somebody looks: open ports, DNS, SSH, shares, what starts by itself (node/inventory/) |
//! | `apps`            | apps in containers (node/containers/; its switch follows the list)  |
//! | `models`          | the providers' policy, `provider_model`, `provider_install`, `provider_power`; the providers are not read either |
//! | `tools`           | the home's list of tools (policy) and `tool_update`: programs of the list are put here, and the copies that are there are told of |
//! | `claude-sessions` | the verbs on Claude sessions (`claude_session`), the list of sessions |
//! | `remote-control`  | turn Claude remote control on (policy) and `claude_restart` it      |
//! | `builds`          | GitHub Actions runners (policy), `runner_start`, `runner_stop` |
//! | `santree`         | this machine's projects opened on the server                       |
//! | `screenshots`     | pictures of a game's window are taken and sent                     |
//! | `awake`           | keep the machine awake (policy)                                    |
//! | `updates`         | say which release of the agent runs here (`agent_pin`), and `check_update` |
//! | an integration's id | its reader runs and answers (crate::integrations)                |
//!
//! Without `state` the machine still says its name, system, addresses, the
//! agent's version and this list: what joining and showing it need
//! (core/status.rs `for_box`). Its own updates from the signed feed do not
//! depend on `updates`.
//!
//! **A list is a list of what is allowed**: an entry a later release adds is
//! refused where the list does not name it. `allow_version` says which names
//! the list knew when it was written, so a release that adds one to what a
//! joined machine already did can write it down (node/permit.rs). A name this
//! agent does not know refuses nothing it knows and is shown on the status
//! page (`unknown`). No key at all is a file from before the list: a joined
//! machine keeps what it had, written out at the first start (permit.rs).
//!
//! **What a refusal looks like.** A policy is masked before anything reads
//! it (shared/settings.rs): the refused features read as off, and what the
//! server asked for is on the status page as `policy_refused`. A command is
//! answered with the `refused` error code and kept under `commands_refused`.
//! The list itself is always in the link's `status` document.

use std::collections::BTreeSet;

use daedalus_core::link::before;
use daedalus_folders::offers::computer;
use serde::{Deserialize, Serialize};

use crate::link::wire::Policy;
use crate::node::checks::Check;

/// One offer of this machine (module doc).
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AllowEntry", type = "string"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Offer {
    State,
    /// Not a part of `state`: an owner who agreed to processor and memory did
    /// not agree to a list of open ports. It is never written down for a
    /// computer that joined before it (node/permit.rs).
    Inventory,
    Apps,
    Awake,
    Updates,
    Tools,
    ClaudeSessions,
    RemoteControl,
    Builds,
    Models,
    Santree,
    Screenshots,
    /// An integration's reader, by its id.
    Integration(&'static str),
}

impl Offer {
    /// Those that are not an integration's.
    const OWN: [Offer; 12] = [
        Offer::State,
        Offer::Inventory,
        Offer::Apps,
        Offer::Awake,
        Offer::Updates,
        Offer::Tools,
        Offer::ClaudeSessions,
        Offer::RemoteControl,
        Offer::Builds,
        Offer::Models,
        Offer::Santree,
        Offer::Screenshots,
    ];

    /// Those of `allow_version` 2. An agent before it did them without asking,
    /// so its list says nothing of them.
    pub const NEW: [Offer; 4] = [Offer::State, Offer::Apps, Offer::Awake, Offer::Updates];

    pub fn all() -> impl Iterator<Item = Offer> {
        let theirs = crate::integrations::ALL;
        Offer::OWN
            .into_iter()
            .chain(theirs.iter().map(|i| Offer::Integration(i.id)))
    }

    /// Its name in config.toml.
    pub fn name(self) -> &'static str {
        match self {
            Offer::State => computer::STATE,
            Offer::Inventory => computer::INVENTORY,
            Offer::Apps => computer::APPS,
            Offer::Awake => computer::AWAKE,
            Offer::Updates => computer::UPDATES,
            Offer::Tools => computer::TOOLS,
            Offer::ClaudeSessions => computer::CLAUDE_SESSIONS,
            Offer::RemoteControl => computer::REMOTE_CONTROL,
            Offer::Builds => computer::BUILDS,
            Offer::Models => computer::MODELS,
            Offer::Santree => computer::SANTREE,
            Offer::Screenshots => computer::SCREENSHOTS,
            Offer::Integration(id) => id,
        }
    }

    /// Its words on a screen, as the app's switch has them.
    pub fn label(self) -> String {
        match self {
            Offer::State => "Show how it is doing".into(),
            Offer::Inventory => "Show what is set up on it".into(),
            Offer::Apps => "Run apps".into(),
            Offer::Awake => "Keep it awake".into(),
            Offer::Updates => "Choose its Daedalus version".into(),
            Offer::Tools => "Keep its tools the same".into(),
            Offer::ClaudeSessions => "Claude sessions".into(),
            Offer::RemoteControl => "Claude Remote Control".into(),
            Offer::Builds => "Run builds".into(),
            Offer::Models => "Run models".into(),
            Offer::Santree => "Open its projects".into(),
            Offer::Screenshots => "Pictures of a game".into(),
            Offer::Integration(id) => crate::integrations::find(id)
                .map_or_else(|| id.into(), |i| i.declared().name.clone()),
        }
    }

    /// What it gives, in a sentence, under the switch.
    pub fn what(self) -> String {
        match self {
            Offer::State => "Its processor, memory, disks and how long it has run.".into(),
            Offer::Inventory => "Its open ports, DNS, remote login (SSH), shared folders and \
                                 what starts by itself. Nothing is changed."
                .into(),
            Offer::Apps => "Apps from your server, in containers. Off removes them and keeps \
                            their folders."
                .into(),
            Offer::Awake => "Your home may keep it from going to sleep.".into(),
            Offer::Updates => "The server may say which version it runs. Off, it still updates \
                               itself."
                .into(),
            Offer::Tools => "The programs on your home's list, Claude Code for one, in the \
                             same version as everywhere. What you installed yourself stays."
                .into(),
            Offer::ClaudeSessions => "See, resume and end its Claude sessions.".into(),
            Offer::RemoteControl => "Claude runs on it, driven from claude.ai or a phone.".into(),
            Offer::Builds => "Builds of your repositories run on it.".into(),
            Offer::Models => "Its models answer your other devices.".into(),
            Offer::Santree => "Terminals and projects, between it and your home.".into(),
            Offer::Screenshots => "The window of a game it reads, while you play.".into(),
            Offer::Integration(_) => "What the game says of itself, while you play.".into(),
        }
    }

    /// Whether this computer has it to give at all.
    pub fn offered(self) -> bool {
        let games = crate::integrations::machine::startable;
        match self {
            Offer::State
            | Offer::Inventory
            | Offer::Awake
            | Offer::Updates
            | Offer::Tools
            | Offer::ClaudeSessions
            | Offer::RemoteControl
            | Offer::Models
            // A Windows shows it, off, with why (node/checks/).
            | Offer::Apps => true,
            Offer::Builds => crate::os::runner::SUPPORTED,
            Offer::Santree => cfg!(unix),
            Offer::Screenshots => !games().is_empty(),
            Offer::Integration(id) => games().iter().any(|i| i.id == id),
        }
    }

    /// Whether a screen offers it. One that is not is switched by its name, at
    /// the machine, and shown while it is on.
    fn shown(self) -> bool {
        self != Offer::Apps || crate::os::containers::SHOWN
    }

    pub fn parse(s: &str) -> Option<Offer> {
        Offer::all().find(|e| e.name() == s)
    }
}

impl Serialize for Offer {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for Offer {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Offer::parse(&name).ok_or_else(|| serde::de::Error::custom("an entry not known here"))
    }
}

impl std::fmt::Display for Offer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// config.toml's `allow`, read: the entries it names, or every one when
/// there is no key, and the names it holds that this agent does not know.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allow {
    /// None: no key, everything allowed.
    list: Option<BTreeSet<Offer>>,
    unknown: Vec<String>,
}

impl Allow {
    /// Everything: no `allow` key.
    pub fn all() -> Self {
        Self::default()
    }

    /// From config.toml's value (`Config::allow`).
    pub fn of(raw: Option<&[String]>) -> Self {
        let Some(raw) = raw else {
            return Self::all();
        };
        let mut list = BTreeSet::new();
        let mut unknown = Vec::new();
        for name in raw {
            match Offer::parse(name.trim()) {
                Some(e) => {
                    list.insert(e);
                }
                None if !unknown.contains(name) => unknown.push(name.clone()),
                None => {}
            }
        }
        Self {
            list: Some(list),
            unknown,
        }
    }

    pub fn permits(&self, e: Offer) -> bool {
        self.list.as_ref().is_none_or(|l| l.contains(&e))
    }

    /// What this computer has to give, each on or off.
    /// None where there is no list: the server itself.
    pub fn switches(&self) -> Vec<Switch> {
        if self.list.is_none() {
            return vec![];
        }
        Offer::all()
            .filter(|e| e.offered() && (e.shown() || self.permits(*e)))
            .map(|e| Switch {
                entry: e.name().into(),
                label: e.label(),
                what: e.what(),
                on: self.permits(e),
                checks: Vec::new(),
            })
            .collect()
    }

    /// The entries named, or None for no key.
    pub fn entries(&self) -> Option<Vec<Offer>> {
        self.list.as_ref().map(|l| l.iter().copied().collect())
    }

    pub fn unknown(&self) -> &[String] {
        &self.unknown
    }

    /// The box's policy as this machine takes it: every feature it may not
    /// have turned off, and the names of what the box asked for that was
    /// refused. A policy that asks for nothing refused is returned as it
    /// came.
    pub fn mask(&self, p: &Policy) -> (Policy, Vec<String>) {
        let mut out = p.clone();
        let mut refused: Vec<String> = Vec::new();
        if !self.permits(Offer::Awake) && out.awake_hold {
            out.awake_hold = false;
            refused.push(Offer::Awake.name().into());
        }
        if !self.permits(Offer::Updates) && out.agent_pin.is_some() {
            out.agent_pin = None;
            refused.push(Offer::Updates.name().into());
        }
        if !self.permits(Offer::RemoteControl) && out.claude_remote_control {
            out.claude_remote_control = false;
            refused.push(Offer::RemoteControl.name().into());
        }
        if !self.permits(Offer::Builds) && !out.runners.is_off() {
            out.runners = Default::default();
            refused.push(Offer::Builds.name().into());
        }
        if !self.permits(Offer::Models) && !out.providers.is_empty() {
            out.providers = Default::default();
            refused.push(Offer::Models.name().into());
        }
        if !self.permits(Offer::Santree) && (out.santree || out.session_host.is_some()) {
            out.santree = false;
            out.session_host = None;
            refused.push(Offer::Santree.name().into());
        }
        if !self.permits(Offer::Tools) && out.tools.is_some() {
            out.tools = None;
            refused.push(Offer::Tools.name().into());
        }
        out.integrations.retain(|id| {
            let ok = crate::integrations::find(id)
                .is_some_and(|i| self.permits(Offer::Integration(i.id)));
            if !ok {
                refused.push(id.clone());
            }
            ok
        });
        (out, refused)
    }
}

/// One command from the box that this machine refused: its entry, the
/// link method (or `command`'s instruction) it came as, and the last time.
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AllowRefused"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    pub entry: Offer,
    pub what: String,
    pub at: String,
    /// How many times since the agent started.
    pub count: u64,
}

/// One switch of the list, as a screen shows it: the words are the agent's, so
/// a server or an app of another release shows one it has never heard of.
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AllowSwitch"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switch {
    #[serde(deserialize_with = "named")]
    pub entry: String,
    pub label: String,
    pub what: String,
    pub on: bool,
    /// What this computer needs for it, looked at (node/checks/). Empty where it
    /// needs nothing, and from an agent before it.
    #[serde(default)]
    pub checks: Vec<Check>,
}

/// The most refused commands kept, one per entry and method.
pub const MAX_REFUSED: usize = 16;

/// `allow` on the status page (module doc).
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AllowView"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// The entries config.toml names; null when it has no `allow` key, and
    /// everything is allowed. A name only the other side knows is left out.
    #[serde(deserialize_with = "known")]
    pub entries: Option<Vec<Offer>>,
    /// The list was written knowing `state`, `apps`, `awake` and `updates`.
    /// False from an agent before them, which does all four unasked.
    pub complete: bool,
    /// What this computer has to give, with its switch. Empty from an agent
    /// before it.
    pub switches: Vec<Switch>,
    /// Names in it this agent does not know (each refuses nothing it knows).
    pub unknown: Vec<String>,
    /// What the box's current policy asks for that this machine refused.
    #[serde(deserialize_with = "all_named")]
    pub policy_refused: Vec<String>,
    /// Commands refused since the agent started, the latest last.
    #[serde(deserialize_with = "known_refused")]
    pub commands_refused: Vec<Refused>,
}

impl View {
    /// Whether the machine that sent this lets the server have `e`.
    pub fn permits(&self, e: Offer) -> bool {
        match &self.entries {
            None => true,
            Some(l) => l.contains(&e) || (!self.complete && Offer::NEW.contains(&e)),
        }
    }
}

fn known<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<Offer>>, D::Error> {
    let Some(names) = Option::<Vec<String>>::deserialize(d)? else {
        return Ok(None);
    };
    let mut list: Vec<Offer> = Vec::new();
    for offer in names.iter().filter_map(|n| Offer::parse(before::offer(n))) {
        if !list.contains(&offer) {
            list.push(offer);
        }
    }
    Ok(Some(list))
}

fn known_refused<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Refused>, D::Error> {
    let rows = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(rows
        .into_iter()
        .filter_map(|mut r| {
            let offer = before::offer(r["entry"].as_str()?).to_string();
            r["entry"] = offer.into();
            serde_json::from_value(r).ok()
        })
        .collect())
}

fn named<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(before::offer(&String::deserialize(d)?).into())
}

fn all_named<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let mut list: Vec<String> = Vec::new();
    for name in Vec::<String>::deserialize(d)? {
        let name = before::offer(&name);
        if !list.iter().any(|n| n == name) {
            list.push(name.into());
        }
    }
    Ok(list)
}

/// Note a refused command in `list`: one row per entry and method, the
/// oldest dropped past `MAX_REFUSED`.
pub fn note(list: &mut Vec<Refused>, entry: Offer, what: &str, at: String) {
    if let Some(i) = list.iter().position(|r| r.entry == entry && r.what == what) {
        let mut r = list.remove(i);
        r.at = at;
        r.count += 1;
        list.push(r);
    } else {
        list.push(Refused {
            entry,
            what: what.to_string(),
            at,
            count: 1,
        });
    }
    if list.len() > MAX_REFUSED {
        list.remove(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::wire::{ProviderPolicy, RunnersPolicy, SessionHost, WantedTool};

    /// A policy that asks for every feature the policy carries.
    fn asks_everything() -> Policy {
        Policy {
            awake_hold: true,
            claude_remote_control: true,
            claude_workdir: Some("/w".into()),
            providers: crate::link::wire::ProvidersPolicy {
                lemonade: Some(ProviderPolicy::default()),
            },
            santree: true,
            session_host: Some(SessionHost {
                address: "box:7789".into(),
                public_key: "00".repeat(32),
            }),
            runners: RunnersPolicy {
                enabled: true,
                parallel: 2,
                pin: None,
            },
            agent_pin: Some("0.39.0".into()),
            integrations: crate::integrations::ALL
                .iter()
                .map(|i| i.id.to_string())
                .collect(),
            tools: Some(vec![WantedTool {
                tool: "codex".into(),
                version: "1.0.0".into(),
                builds: Default::default(),
                take_over: false,
            }]),
        }
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_key_allows_everything_and_masks_nothing() {
        let a = Allow::of(None);
        for e in Offer::all() {
            assert!(a.permits(e), "{e}");
        }
        assert_eq!(a.entries(), None);
        let p = asks_everything();
        assert_eq!(a.mask(&p), (p, vec![]));
    }

    #[test]
    fn every_entry_listed_is_the_same_as_no_key() {
        let all: Vec<String> = Offer::all().map(|e| e.name().to_string()).collect();
        let a = Allow::of(Some(&all));
        for e in Offer::all() {
            assert!(a.permits(e), "{e}");
        }
        let p = asks_everything();
        assert_eq!(a.mask(&p), (p, vec![]));
    }

    #[test]
    fn an_empty_list_refuses_everything() {
        let a = Allow::of(Some(&[]));
        for e in Offer::all() {
            assert!(!a.permits(e), "{e}");
        }
        let (p, refused) = a.mask(&asks_everything());
        let mut want = names(&[
            "awake",
            "updates",
            "remote-control",
            "builds",
            "models",
            "santree",
            "tools",
        ]);
        want.extend(asks_everything().integrations);
        assert_eq!(refused, want);
        assert!(p.integrations.is_empty());
        assert!(!p.claude_remote_control && !p.santree);
        assert!(p.runners.is_off() && p.providers.is_empty() && p.session_host.is_none());
        assert!(!p.awake_hold && p.agent_pin.is_none() && p.tools.is_none());
    }

    /// The card's proof: each entry removed in turn refuses that one
    /// feature and no other.
    #[test]
    fn each_entry_removed_in_turn_refuses_that_one_alone() {
        let full = asks_everything();
        for gone in Offer::all() {
            let list: Vec<String> = Offer::all()
                .filter(|e| *e != gone)
                .map(|e| e.name().to_string())
                .collect();
            let a = Allow::of(Some(&list));
            for e in Offer::all() {
                assert_eq!(a.permits(e), e != gone, "{gone} removed, {e}");
            }
            let (p, refused) = a.mask(&full);
            let mut want = full.clone();
            match gone {
                Offer::RemoteControl => want.claude_remote_control = false,
                Offer::Builds => want.runners = RunnersPolicy::default(),
                Offer::Models => want.providers = Default::default(),
                Offer::Santree => {
                    want.santree = false;
                    want.session_host = None;
                }
                // Not carried by the policy: a command, a reader.
                Offer::ClaudeSessions
                | Offer::Screenshots
                | Offer::State
                | Offer::Inventory
                | Offer::Apps => {}
                Offer::Awake => want.awake_hold = false,
                Offer::Updates => want.agent_pin = None,
                Offer::Tools => want.tools = None,
                Offer::Integration(id) => want.integrations.retain(|w| w != id),
            }
            assert_eq!(p, want, "{gone} removed");
            let policy_entry = matches!(
                gone,
                Offer::RemoteControl
                    | Offer::Awake
                    | Offer::Updates
                    | Offer::Builds
                    | Offer::Models
                    | Offer::Santree
                    | Offer::Tools
                    | Offer::Integration(_)
            );
            assert_eq!(
                refused,
                if policy_entry {
                    vec![gone.name().to_string()]
                } else {
                    vec![]
                }
            );
        }
    }

    #[test]
    fn a_policy_that_asks_for_nothing_refused_reports_nothing() {
        let a = Allow::of(Some(&[]));
        let off = Policy {
            claude_remote_control: false,
            awake_hold: false,
            ..Policy::default()
        };
        assert_eq!(a.mask(&off), (off, vec![]));
    }

    #[test]
    fn unknown_names_are_kept_once_and_refuse_nothing_known() {
        let a = Allow::of(Some(&names(&[
            "builds",
            "screenshot",
            "screenshot",
            " league ",
        ])));
        assert_eq!(a.unknown(), ["screenshot"]);
        assert_eq!(
            a.entries(),
            Some(vec![Offer::Builds, Offer::Integration("league")])
        );
        assert!(!a.permits(Offer::Screenshots));
    }

    /// An agent of 0.46 sends no `complete`: what it did unasked it still does.
    #[test]
    fn an_older_agents_view_keeps_what_it_did() {
        let view = |s: &str| serde_json::from_str::<View>(s).unwrap();
        let none =
            view(r#"{"entries":null,"unknown":[],"policy_refused":[],"commands_refused":[]}"#);
        assert!(Offer::all().all(|e| none.permits(e)));
        let some = view(r#"{"entries":["runners","providers","builds","from_the_future"]}"#);
        assert!(some.permits(Offer::Builds) && some.permits(Offer::State));
        assert_eq!(some.entries, Some(vec![Offer::Builds, Offer::Models]));
        assert!(!some.permits(Offer::RemoteControl));
        let new = view(r#"{"entries":["builds"],"complete":true}"#);
        assert!(!new.permits(Offer::State) && new.permits(Offer::Builds));
    }

    #[test]
    fn names_are_the_wire_names() {
        for e in Offer::all() {
            assert_eq!(
                serde_json::to_string(&e).unwrap(),
                format!("\"{}\"", e.name())
            );
            assert_eq!(Offer::parse(e.name()), Some(e));
        }
    }

    #[test]
    fn refusals_are_one_row_per_entry_and_method_and_bounded() {
        let mut l = Vec::new();
        note(&mut l, Offer::Builds, "runner_start", "t1".into());
        note(&mut l, Offer::Models, "provider_model", "t2".into());
        note(&mut l, Offer::Builds, "runner_start", "t3".into());
        assert_eq!(l.len(), 2);
        assert_eq!(l[1].entry, Offer::Builds);
        assert_eq!((l[1].at.as_str(), l[1].count), ("t3", 2));
        for i in 0..40 {
            note(&mut l, Offer::Santree, &format!("m{i}"), "t".into());
        }
        assert_eq!(l.len(), MAX_REFUSED);
        assert_eq!(l.last().unwrap().what, "m39");
    }

    #[test]
    fn a_switch_no_screen_offers_yet_is_shown_while_it_is_on() {
        let shows = |on: &[Offer]| {
            let list: Vec<String> = on.iter().map(|e| e.name().into()).collect();
            let all = Allow::of(Some(&list)).switches();
            all.iter().any(|s| s.entry == Offer::Apps.name())
        };
        assert_eq!(shows(&[]), crate::os::containers::SHOWN);
        assert!(shows(&[Offer::Apps]));
    }
}
