//! `app.json`: what an app is, what runs, what it needs (contract, section 3).

use crate::json::At;
use crate::offers;
use crate::says::{self, hint};
use crate::{chars, names, Reading};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::num::{NonZeroU16, NonZeroU32};

type Map<T> = BTreeMap<String, T>;

fn no(b: &bool) -> bool {
    !b
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct App {
    pub version: u32,
    pub id: String,
    pub name: String,
    /// One sentence: what it does for a person.
    pub about: String,
    pub category: Category,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub things: Map<Thing>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub runs: Map<Run>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub folders: Map<Folder>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub files: Map<File>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub addresses: Map<Address>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub needs: Map<Need>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub offers: Map<Offer>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub secrets: Map<Secret>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub settings: Map<Setting>,
}

/// Where it is in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Media,
    Household,
    Health,
    Games,
    Ai,
    Messages,
    Work,
    Network,
    System,
}
impl Category {
    /// Where the pages of today are.
    pub fn rail(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Household | Self::Work => "home",
            Self::Health => "health",
            Self::Games => "gaming",
            Self::Ai => "ai",
            Self::Messages => "communications",
            Self::Network => "network",
            Self::System => "system",
        }
    }
}

/// One program with one version.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Thing {
    pub from: From,
    pub source: Source,
    /// What moves together with this one, always the same version.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct From {
    pub kind: Bytes,
    pub at: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Bytes {
    Image,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub kind: News,
    pub at: String,
    /// The tag of a version, when it is not the plain version: `v{version}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum News {
    Github,
    GithubTags,
    Image,
}

/// One container.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Run {
    /// Its thing, when that has another name than the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub folders: Map<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub files: Map<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub environment: Map<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<String>,
    /// No default: a home that holds the others back asks each one.
    pub internet: bool,
    /// Only while this optional need is met, or the answer to this setting is yes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<Ready>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_seconds: Option<NonZeroU32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ready {
    pub port: NonZeroU16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Folder {
    pub keeps: Keeps,
    /// The user inside the container that owns it.
    #[serde(default)]
    pub uid: u16,
    /// The home's folder with this name, which other apps see too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    #[serde(default, skip_serializing_if = "no")]
    pub read_only: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Keeps {
    State,
    Library,
    Cache,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A file of the folder's `files/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Address {
    pub run: String,
    pub port: NonZeroU16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<SignIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in_as: Option<SignedInAs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Open>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<Direct>,
}
/// Who asks who it is.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SignIn {
    Home,
    Own,
}
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Direct {
    Tcp,
    Udp,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedInAs {
    pub header: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<Claim>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Claim {
    Email,
}
/// What passes without the home's sign-in, because the app checks it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prefixes: Vec<String>,
    /// Each carries a secret the app checks: every visit has the others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<String>,
}

/// Every word any need may have; which one may have which is `offers::OFFERS`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Need {
    /// What does not work without it. Absent: nothing works without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub callbacks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub logout: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<String>,
    /// Who answers, where it is not the one of `web`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<NonZeroU16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub show: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
}
impl Need {
    fn said(&self) -> impl Iterator<Item = &'static str> {
        [
            ("also", !self.also.is_empty()),
            ("extensions", !self.extensions.is_empty()),
            ("callbacks", !self.callbacks.is_empty()),
            ("logout", !self.logout.is_empty()),
            ("launch", self.launch.is_some()),
            ("run", self.run.is_some()),
            ("port", self.port.is_some()),
            ("path", self.path.is_some()),
            ("about", self.about.is_some()),
            ("show", !self.show.is_empty()),
            ("runs", !self.runs.is_empty()),
        ]
        .into_iter()
        .filter_map(|(word, said)| said.then_some(word))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub run: String,
    pub port: NonZeroU16,
    /// The secret of this app that opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// Made by the home, once, unless a person is asked for it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Secret {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    #[serde(default, skip_serializing_if = "no")]
    pub optional: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    pub label: String,
    /// Yes or no, a number, or text.
    pub default: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

impl App {
    /// The run named like the app, or the only one.
    pub fn main_run(&self) -> Option<&str> {
        let named = self.runs.get_key_value(&self.id);
        let only = || self.runs.iter().next().filter(|_| self.runs.len() == 1);
        named.or_else(only).map(|(id, _)| id.as_str())
    }

    /// A setting that is answered with yes or no.
    fn yes_or_no(&self, id: &str) -> bool {
        self.settings
            .get(id)
            .is_some_and(|s| s.default.is_boolean())
    }

    /// The thing a run is a container of.
    pub fn thing_of<'a>(&'a self, run: &'a str) -> &'a str {
        self.runs[run].uses.as_deref().unwrap_or(run)
    }

    /// Who answers a need that others ask of this app: its own words, or `web`.
    pub fn answers<'a>(&'a self, need: &'a Need) -> Option<(&'a str, u16)> {
        let web = self.addresses.get("web");
        let run = need.run.as_deref().or(web.map(|w| w.run.as_str()))?;
        // The port of `web` is that of its own run only.
        let same = web.filter(|w| w.run == run).map(|w| w.port);
        Some((run, need.port.or(same)?.get()))
    }
}

/// The name of a part beside the others, its container's on NixOS, and of a
/// thing beside the other versions: the app's own for the one named like it.
pub fn part_name(app: &str, own: &str) -> String {
    match own == app {
        true => app.into(),
        false => format!("{app}-{own}"),
    }
}

const TEXT: &str = "a text, not empty";

/// What the types cannot say: every name points at something, and the words of
/// one place go together.
struct Check<'a, 'r> {
    app: &'a App,
    at: At,
    r: &'a mut Reading<'r>,
}

const PATH: &str = "a path like /api/health, of letters, digits and . _ ~ - / ? = & %";
const PLACE: &str = "a place in the container like /data, of letters, digits and . _ + - /";

impl Check<'_, '_> {
    fn say(&mut self, what: &says::Sentence, place: &[&str], gaps: &[(&str, &dyn Display)]) {
        let at = self.at.to(place);
        let mut all: Vec<(&str, &dyn Display)> = vec![("at", &at)];
        all.extend(gaps);
        self.r.said.push(what.with(&all));
    }
    fn must(&mut self, ok: bool, place: &[&str], kind: &str) {
        if !ok {
            self.say(says::NOT_A, place, &[("kind", &kind)]);
        }
    }
    fn points<T>(&mut self, all: &Map<T>, place: &str, id: &str, at: &[&str]) {
        if !all.contains_key(id) {
            self.say(says::NO_SUCH, at, &[("place", &place), ("id", &id)]);
        }
    }
    /// What others reach does not go away with an answer.
    fn stays(&mut self, run: &str, at: &[&str]) {
        let a = self.app;
        let when = a.runs.get(run).and_then(|r| r.when.as_deref());
        let what = "a run that no setting turns off";
        self.must(!when.is_some_and(|w| a.yes_or_no(w)), at, what);
    }
    fn ids<'k>(&mut self, place: &str, ids: impl Iterator<Item = &'k String>) {
        for key in ids.filter(|k| !chars::id(k)) {
            self.say(says::BAD_ID, &[place], &[("id", key)]);
        }
    }

    fn all(&mut self) {
        let a = self.app;
        for (place, text) in [("name", &a.name), ("about", &a.about)] {
            self.must(!text.trim().is_empty(), &[place], TEXT);
        }
        self.ids("things", a.things.keys());
        self.ids("runs", a.runs.keys());
        self.ids("folders", a.folders.keys());
        self.ids("files", a.files.keys());
        self.ids("addresses", a.addresses.keys());
        self.ids("needs", a.needs.keys());
        self.ids("offers", a.offers.keys());
        self.ids("secrets", a.secrets.keys());
        self.ids("settings", a.settings.keys());
        self.things();
        for (name, run) in &a.runs {
            self.run(name, run);
        }
        self.folders();
        self.files();
        for (name, address) in &a.addresses {
            self.address(name, address);
        }
        for (name, need) in &a.needs {
            self.need(name, need);
        }
        for (name, offer) in &a.offers {
            self.points(&a.runs, "runs", &offer.run, &["offers", name, "run"]);
            self.stays(&offer.run, &["offers", name, "run"]);
            if let Some(key) = &offer.key {
                self.points(&a.secrets, "secrets", key, &["offers", name, "key"]);
            }
        }
        for (name, s) in &a.secrets {
            if s.optional && s.ask.is_none() {
                let what = "asked for, or it is never missing. Add \"ask\"";
                self.must(false, &["secrets", name, "optional"], what);
            }
        }
        for name in a.settings.keys().filter(|s| a.needs.contains_key(*s)) {
            self.say(says::TWO_OF_ONE_ID, &[], &[("id", name)]);
        }
        for (name, s) in &a.settings {
            let place = ["settings", name, "default"];
            let plain = s.default.is_boolean() || s.default.is_i64() || s.default.is_string();
            self.must(plain, &place, "true or false, a whole number or a text");
            let label = !s.label.trim().is_empty();
            self.must(label, &["settings", name, "label"], TEXT);
            let chosen = |c: &String| Some(c.as_str()) == s.default.as_str();
            let among = s.choices.is_empty() || s.choices.iter().any(chosen);
            self.must(among, &place, "one of its choices");
        }
    }

    fn things(&mut self) {
        let a = self.app;
        for (name, t) in &a.things {
            let used = |t: &str| a.runs.keys().any(|r| a.thing_of(r) == t);
            let with = |o: &Thing| o.with.contains(name);
            if !used(name) && !a.things.values().any(with) {
                self.say(says::UNUSED, &["things", name], &[]);
            }
            const IMAGE: &str =
                "a whole image name without a version, like docker.io/library/redis";
            self.must(
                chars::image(&t.from.at),
                &["things", name, "from", "at"],
                IMAGE,
            );
            let place = ["things", name, "source", "at"];
            match t.source.kind {
                News::Image => self.must(chars::image(&t.source.at), &place, IMAGE),
                _ => {
                    let ok = chars::repository(&t.source.at);
                    self.must(ok, &place, "an owner and a repository, like somebody/notes");
                }
            }
            if let Some(tag) = &t.source.tag {
                let place = ["things", name, "source", "tag"];
                let what = "a tag with {version} in it, like v{version}";
                self.must(chars::tag(tag), &place, what);
            }
            for other in &t.with {
                self.points(&a.things, "things", other, &["things", name, "with"]);
            }
        }
    }

    fn run(&mut self, name: &str, r: &Run) {
        let a = self.app;
        let place = |word| ["runs", name, word];
        // Ours are measured before they come: an app without an end can take
        // the memory of all the others.
        if self.r.from == crate::From::Daedalus && r.memory_mb.is_none() {
            self.say(says::MISSING, &["runs", name], &[("word", &"memoryMb")]);
        }
        let thing = a.thing_of(name);
        self.points(&a.things, "things", thing, &["runs", name]);
        for (id, to) in &r.folders {
            self.points(&a.folders, "folders", id, &place("folders"));
            self.must(chars::place(to), &["runs", name, "folders", id], PLACE);
        }
        for (id, to) in &r.files {
            self.points(&a.files, "files", id, &place("files"));
            self.must(chars::place(to), &["runs", name, "files", id], PLACE);
        }
        for (key, value) in &r.environment {
            let at = self.at.to(&["runs", name, "environment", key]);
            let what = "the name of a variable: letters, digits and _";
            let place = ["runs", name, "environment", key];
            self.must(chars::variable(key), &place, what);
            names::check(a, &at, value, None, &mut self.r.said);
        }
        for name in r.arguments.iter().flat_map(|v| names::all(v)) {
            self.say(says::NO_NAMES, &place("arguments"), &[("name", &name)]);
        }
        if let Some(when) = &r.when {
            let need = a.needs.get(when).is_some_and(|n| n.optional.is_some());
            let what = "an optional need, or a setting of yes or no";
            self.must(need || a.yes_or_no(when), &place("when"), what);
        }
        for other in &r.depends_on {
            self.points(&a.runs, "runs", other, &place("dependsOn"));
        }
        if self.waits_for(name, name, &mut BTreeSet::new()) {
            self.say(says::BEFORE_ITSELF, &place("dependsOn"), &[]);
        }
        if let Some(at) = r.ready.as_ref().and_then(|r| r.path.as_ref()) {
            self.must(chars::path(at), &["runs", name, "ready", "path"], PATH);
        }
        let long = r.stop_seconds.is_some_and(|s| s.get() > 120);
        self.must(!long, &place("stopSeconds"), "120 at most");
    }

    fn waits_for<'s>(&'s self, run: &str, end: &str, seen: &mut BTreeSet<&'s str>) -> bool {
        let next = self.app.runs.get(run).into_iter();
        let mut next = next.flat_map(|r| &r.depends_on);
        next.any(|n| n == end || (seen.insert(n) && self.waits_for(n, end, seen)))
    }

    fn folders(&mut self) {
        let a = self.app;
        for (name, f) in &a.folders {
            if !a.runs.values().any(|r| r.folders.contains_key(name)) {
                self.say(says::UNUSED, &["folders", name], &[]);
            }
            if let Some(shared) = f.shared.as_ref().filter(|s| !chars::id(s)) {
                self.say(
                    says::BAD_ID,
                    &["folders", name, "shared"],
                    &[("id", shared)],
                );
            }
            let part = f.part.as_ref();
            self.must(
                part.is_none_or(|p| f.shared.is_some() && chars::part(p)),
                &["folders", name, "part"],
                "a folder inside a shared one",
            );
        }
    }

    fn files(&mut self) {
        let a = self.app;
        for (name, f) in &a.files {
            // The needs that are met wherever it is read.
            let mut readers = a.runs.values().filter(|r| r.files.contains_key(name));
            let Some(first) = readers.next() else {
                self.say(says::UNUSED, &["files", name], &[]);
                continue;
            };
            let when = first.when.as_deref();
            let met = when.filter(|w| readers.all(|r| r.when.as_deref() == Some(w)));
            let met: Vec<&str> = met.into_iter().collect();
            match (&f.text, &f.from) {
                (Some(text), None) => {
                    let at = self.at.to(&["files", name, "text"]);
                    names::check(a, &at, text, Some(&met), &mut self.r.said);
                }
                (None, Some(from)) => {
                    match self.r.text(from).filter(|_| from.starts_with("files/")) {
                        Some(text) => {
                            let at = At::file(self.r.folder, from);
                            names::check(a, &at, &text, Some(&met), &mut self.r.said);
                        }
                        None => {
                            let place = ["files", name, "from"];
                            self.must(
                                false,
                                &place,
                                "a text file of this folder, like files/tools.yaml",
                            );
                        }
                    }
                }
                (Some(_), Some(_)) => {
                    let both: [(&str, &dyn Display); 2] = [("one", &"text"), ("other", &"from")];
                    self.say(says::TOGETHER, &["files", name], &both);
                }
                (None, None) => self.say(says::MISSING, &["files", name], &[("word", &"text")]),
            }
        }
    }

    fn address(&mut self, name: &str, w: &Address) {
        let a = self.app;
        let place = |word| ["addresses", name, word];
        self.points(&a.runs, "runs", &w.run, &place("run"));
        self.stays(&w.run, &place("run"));
        for (word, said) in [
            ("health", w.health.is_some()),
            ("signIn", w.sign_in.is_some()),
        ] {
            match (w.direct, said) {
                (Some(_), true) => {
                    let both: [(&str, &dyn Display); 2] = [("one", &"direct"), ("other", &word)];
                    self.say(says::TOGETHER, &["addresses", name], &both);
                }
                (None, false) => {
                    self.say(says::MISSING, &["addresses", name], &[("word", &word)]);
                }
                _ => {}
            }
        }
        if let Some(health) = &w.health {
            self.must(chars::path(health), &place("health"), PATH);
        }
        let home = w.sign_in == Some(SignIn::Home);
        const BEHIND: &str = "with \"signIn\": \"home\"";
        if let Some(open) = &w.open {
            self.must(home, &place("open"), BEHIND);
            let mut all = open.paths.iter().chain(&open.prefixes);
            let all = all.all(|p| chars::open(p));
            self.must(all, &place("open"), "paths like /api, not / itself");
            let all = open.headers.iter().all(|h| chars::key_header(h));
            self.must(
                all,
                &["addresses", name, "open", "headers"],
                "headers that carry a key and say so, like X-Api-Key or Authorization",
            );
        }
        if let Some(who) = &w.signed_in_as {
            self.must(home, &place("signedInAs"), BEHIND);
            self.must(
                chars::header(&who.header),
                &place("signedInAs"),
                "in a header with a plain name",
            );
            let plain = who.user.as_ref().is_none_or(|u| chars::person(u));
            let what = "a user of letters, digits and . _ - @";
            self.must(plain, &["addresses", name, "signedInAs", "user"], what);
            let ways = [
                who.claim.is_some(),
                who.user.is_some(),
                who.setting.is_some(),
            ];
            let one = ways.iter().filter(|w| **w).count() == 1;
            self.must(one, &place("signedInAs"), "one of claim, user and setting");
            if let Some(setting) = &who.setting {
                self.points(&a.settings, "settings", setting, &place("signedInAs"));
            }
        }
    }

    fn need(&mut self, name: &str, n: &Need) {
        let a = self.app;
        let place = |word| ["needs", name, word];
        let words = offers::known(name).map_or(&[][..], |o| o.words);
        for word in n.said().filter(|w| !words.contains(w)) {
            let gaps: [(&str, &dyn Display); 2] = [("word", &word), ("hint", &"")];
            self.say(says::UNKNOWN_WORD, &["needs", name], &gaps);
        }
        if let Some(why) = &n.optional {
            let what = "a sentence that says what does not work without it";
            self.must(!why.trim().is_empty(), &place("optional"), what);
        }
        for run in n.runs.iter().chain(&n.run) {
            self.points(&a.runs, "runs", run, &["needs", name]);
        }
        let paths = n.callbacks.iter().chain(&n.logout);
        for x in paths.chain(&n.launch).chain(&n.path) {
            self.must(chars::path(x), &["needs", name], PATH);
        }
        for also in n.also.iter().filter(|a| !chars::id(a)) {
            self.say(says::BAD_ID, &place("also"), &[("id", also)]);
        }
        let plain = n.extensions.iter().all(|x| chars::word(x));
        self.must(plain, &place("extensions"), "names of extensions");
        if let ("metrics", Some((run, _))) = (name, a.answers(n)) {
            self.stays(run, &["needs", name, "run"]);
        }
        let missing: &[&str] = match name {
            "sign-in" if n.callbacks.is_empty() => &["callbacks"],
            "exit" | "graphics" if n.runs.is_empty() => &["runs"],
            "dashboards" if n.show.is_empty() => &["show"],
            // Code of ours may answer instead of a run.
            "assistants" | "metrics" if a.answers(n).is_none() && !self.r.brings_code() => {
                &["run", "port"]
            }
            _ => &[],
        };
        for word in missing {
            self.say(says::MISSING, &["needs", name], &[("word", word)]);
        }
        for file in &n.show {
            let there = file.starts_with("files/") && self.r.tree.contains_key(file);
            self.must(there, &place("show"), "files of this folder");
        }
    }
}

/// The handler of `app.json`.
pub fn read(r: &mut Reading) {
    let at = At::file(r.folder, "app.json");
    let Some(app) = r.document::<App>("app.json") else {
        return;
    };
    if app.id != r.folder {
        let gaps: [(&str, &dyn Display); 3] = [
            ("folder", &r.folder),
            ("file", &"app.json"),
            ("id", &app.id),
        ];
        r.said.push(says::OTHER_ID.with(&gaps));
    } else if !chars::id(&app.id) {
        r.said
            .push(says::BAD_ID.with(&[("at", &at.to(&["id"])), ("id", &app.id)]));
    }
    Check { app: &app, at, r }.all();
    r.app = Some(app);
}

/// Words that are not there, with the nearest of `all`.
pub(crate) fn choices(at: &At, word: &str, all: &[&str]) -> String {
    says::NOT_ONE_OF.with(&[
        ("at", at),
        ("word", &word),
        ("choices", &all.join(", ")),
        ("hint", &hint(word, all.iter().copied())),
    ])
}
