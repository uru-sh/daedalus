//! `page.json`: what the app's page asks it, and the boards that show it
//! (contract, section 5). Here it is read and held against its samples. What is
//! wrong with it takes away only the boards: the app runs, and its page says it.

use crate::json::{self, At};
use crate::says;
use crate::take::{self, Take};
use crate::{chars, Reading};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Display;

type Map<T> = BTreeMap<String, T>;

/// What page.json takes of the samples, and the day it is in them.
const EXPECT: &str = "expect";
const TODAY: &str = "today";

// The most of each: a page is looked at, and an app is not trusted.
const READS: usize = 8;
pub const TAKES: usize = 16;
const FIELDS: usize = 8;
const TESTS: usize = 4;
const BOARDS: usize = 8;
const FACTS: usize = 12;
const LINES: usize = 4;
/// Letters of a name or a title, and of a text.
const NAME: usize = 60;
const TEXT: usize = 300;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Page {
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub reads: Map<Read>,
    /// Which value is the app's own version, if it says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_version: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boards: Vec<Board>,
    /// The address whose page is shown instead, in a frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// One GET, and the values that leave the app.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub get: String,
    /// Of `addresses`; `web` where it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
    pub take: Map<Take>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub header: String,
    pub secret: String,
}
impl Read {
    pub fn address(&self) -> &str {
        self.address.as_deref().unwrap_or("web")
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub title: String,
    /// Also on the first page of the app's place in the menu.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub front: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Fact>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    /// A value that is a list, whose fields are `title`, `text` and `value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fact {
    pub name: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn_above: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Unit>,
}
/// A chart: of each one in a list, its moment and its number.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub name: String,
    pub rows: String,
    pub at: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Unit>,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Bytes,
    Seconds,
    Percent,
    Ms,
    Mbps,
}

impl Page {
    /// `chores.late`
    fn taken(&self, value: &str) -> Option<&Take> {
        let (read, take) = value.split_once('.')?;
        self.reads.get(read)?.take.get(take)
    }
    /// One of its tests is about the day it is.
    pub fn asks_the_day(&self) -> bool {
        let mut takes = self.reads.values().flat_map(|r| r.take.values());
        takes.any(Take::asks_the_day)
    }
}

/// Says what is wrong at a place of page.json.
struct Say<'a> {
    file: At,
    said: &'a mut Vec<String>,
}
impl Say<'_> {
    fn say(&mut self, what: &says::Sentence, place: &[&str], gaps: &[(&str, &dyn Display)]) {
        let at = self.file.to(place);
        let mut all: Vec<(&str, &dyn Display)> = vec![("at", &at)];
        all.extend(gaps);
        self.said.push(what.with(&all));
    }
    fn must(&mut self, ok: bool, place: &[&str], kind: &str) {
        if !ok {
            self.say(says::NOT_A, place, &[("kind", &kind)]);
        }
    }
    fn most(&mut self, got: usize, most: usize, place: &[&str], of: &str) {
        self.must(got <= most, place, &format!("{most}{of} at most"));
    }
    fn no_such(&mut self, place: &[&str], what: &str, id: &str) {
        self.say(says::NO_SUCH, place, &[("place", &what), ("id", &id)]);
    }
}

/// The handler of `page.json`, an app's or a group's.
pub fn read(r: &mut Reading) {
    let file = At::file(r.folder, "page.json");
    let Some(page) = r.document::<Page>("page.json") else {
        return;
    };
    let mut to = Say {
        file,
        said: &mut r.said,
    };
    if r.group.is_some() {
        // It reads nothing itself: a value names the app first.
        for (word, said) in [
            ("reads", !page.reads.is_empty()),
            ("runningVersion", page.running_version.is_some()),
            ("own", page.own.is_some()),
            ("path", page.path.is_some()),
        ] {
            if said {
                to.say(says::UNKNOWN_WORD, &[], &[("word", &word), ("hint", &"")]);
            }
        }
        r.page = Some(page);
        return;
    }
    let Some(app) = &r.app else { return };
    to.most(page.reads.len(), READS, &["reads"], "");
    for (name, read) in &page.reads {
        let address = read.address();
        if !app.addresses.contains_key(address) {
            to.no_such(&["reads", name], "app.json, addresses,", address);
        }
        reading(&mut to, name, read);
        if let Some(key) = &read.key {
            if !app.secrets.contains_key(&key.secret) {
                to.no_such(&["reads", name, "key"], "app.json, secrets,", &key.secret);
            }
        }
    }
    if !page.reads.is_empty() {
        for file in page.reads.keys().map(String::as_str).chain([EXPECT]) {
            let file = format!("samples/{file}.json");
            if !r.tree.contains_key(&file) {
                to.say(says::MISSING, &["reads"], &[("word", &file)]);
            }
        }
    }
    boards(&mut to, &page);
    if let Some(own) = &page.own {
        if !app.addresses.contains_key(own) {
            to.no_such(&["own"], "app.json, addresses,", own);
        }
        if !(page.boards.is_empty() && page.reads.is_empty()) {
            let both: [(&str, &dyn Display); 2] = [("one", &"own"), ("other", &"boards")];
            to.say(says::TOGETHER, &[], &both);
        }
    } else if page.path.is_some() {
        to.say(says::MISSING, &[], &[("word", &"own")]);
    }
    let path = page.path.as_ref().is_none_or(|p| chars::path(p));
    to.must(path, &["path"], "a path like /admin");
    r.page = Some(page);
}

fn reading(to: &mut Say, name: &str, read: &Read) {
    // Its sample is a file of this name, beside `expect` and its `today`.
    let own = chars::id(name) && !matches!(name, EXPECT | TODAY);
    let what = "a name like an id, and not expect or today";
    to.must(own, &["reads", name], what);
    let get = ["reads", name, "get"];
    to.must(chars::path(&read.get), &get, "a path like /api/stats");
    to.most(read.get.len(), 500, &get, " letters");
    if let Some(key) = &read.key {
        let plain = chars::sent_header(&key.header.to_ascii_lowercase());
        let what = "in a header for a key, like X-Api-Key, and not one a sign-in sets";
        to.must(plain, &["reads", name, "key"], what);
    }
    let some = !read.take.is_empty();
    to.must(some, &["reads", name, "take"], "at least one value");
    to.most(read.take.len(), TAKES, &["reads", name, "take"], "");
    for (own, take) in &read.take {
        let place = ["reads", name, "take", own];
        let what = "a name of letters, digits, _ and -";
        to.must(chars::word(own) && own.len() <= NAME, &place, what);
        let Take::Of(of) = take else { continue };
        let one = of.count.is_some() != of.list.is_some();
        to.must(one, &place, "a count or a list, one of them");
        let plain = of.count.is_none() || of.first.is_none() && of.fields.is_empty();
        to.must(plain, &place, "a count without fields and first");
        let first = of.first.is_none_or(|n| (1..=take::MOST).contains(&n));
        to.must(
            first,
            &place,
            &format!("of the first {} at most", take::MOST),
        );
        to.most(of.fields.len(), FIELDS, &place, " fields");
        to.most(of.only.len(), TESTS, &place, " tests");
        let one = |t: &take::Test| {
            let tests = [t.is.is_some(), t.not.is_some(), t.before.is_some()];
            tests.iter().filter(|t| **t).count() == 1
        };
        let tests = of.only.values().all(one);
        to.must(tests, &place, "tests with one of is, not and before");
    }
}

fn boards(to: &mut Say, page: &Page) {
    to.most(page.boards.len(), BOARDS, &["boards"], "");
    // What stands where: one value, or a list with these fields.
    let mut stands: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    for board in &page.boards {
        let place = ["boards", board.title.as_str()];
        to.most(board.facts.len(), FACTS, &place, " facts");
        to.most(board.lines.len(), LINES, &place, " lines");
        let text = board.text.iter().map(|t| (t, TEXT));
        let names = board.facts.iter().map(|f| &f.name);
        let names = names.chain(board.lines.iter().map(|l| &l.name));
        let names = names.chain([&board.title]).map(|n| (n, NAME));
        for (text, most) in names.chain(text) {
            to.must(
                !text.trim().is_empty(),
                &place,
                "a text that says something",
            );
            to.most(text.chars().count(), most, &place, " letters in a text");
        }
        stands.extend(board.facts.iter().map(|f| ("boards", &*f.value, vec![])));
        let rows = board.rows.iter();
        stands.extend(rows.map(|r| ("boards", &**r, vec!["title"])));
        let lines = board.lines.iter();
        stands.extend(lines.map(|l| ("boards", &*l.rows, vec![&*l.at, &*l.value])));
    }
    let version = page.running_version.iter();
    stands.extend(version.map(|v| ("runningVersion", &**v, vec![])));
    for (place, value, wants) in stands {
        let Some(take) = page.taken(value) else {
            to.no_such(&[place], "reads", value);
            continue;
        };
        match (take.fields(), wants.is_empty()) {
            (None, true) => {}
            (Some(_), true) => to.must(false, &[place, value], "one value, and it is a list"),
            (None, false) => to.must(false, &[place, value], "a list with fields"),
            (Some(has), false) => {
                for field in wants.iter().filter(|w| !has.contains_key(**w)) {
                    to.no_such(&[place, value], "fields", field);
                }
            }
        }
    }
}

/// The handler of `samples/`: what page.json takes of each is what
/// `expect.json` says.
pub fn samples(r: &mut Reading) {
    let none = Page::default();
    let page = r.page.as_ref().unwrap_or(&none);
    // A page that was not read says nothing about its samples.
    let read = r.page.is_some() || !r.tree.contains_key("page.json");
    let mut said = Vec::new();
    let mut answers = Map::new();
    for (file, bytes) in r.tree.iter().filter(|(f, _)| f.starts_with("samples/")) {
        let name = file["samples/".len()..].strip_suffix(".json");
        match name.filter(|n| *n == EXPECT || page.reads.contains_key(*n)) {
            Some(name) => {
                let at = At::file(r.folder, file);
                if let Some(answer) = json::parse(&at, bytes, &mut said) {
                    answers.insert(name.to_owned(), answer);
                }
            }
            None if read => {
                said.push(says::UNKNOWN_FILE.with(&[("folder", &r.folder), ("file", file)]));
            }
            None => {}
        }
    }
    if let Some(expect) = answers.remove(EXPECT).filter(|_| read) {
        let at = At::file(r.folder, "samples/expect.json");
        // Of the day the samples are from, or a folder would turn wrong one day.
        let today = expect[TODAY].as_str().unwrap_or_default();
        let day = match &expect[TODAY] {
            Value::Null if page.asks_the_day() => {
                Some(says::MISSING.with(&[("at", &at), ("word", &TODAY)]))
            }
            Value::Null => None,
            _ if chars::day(today) => None,
            _ => Some(
                says::NOT_A.with(&[("at", &at.to(&[TODAY])), ("kind", &"a day like 2026-12-28")]),
            ),
        };
        if let Some(why) = day {
            // Without its day no count means anything.
            r.said.extend(said);
            return r.said.push(why);
        }
        let words = expect.as_object().into_iter().flatten().map(|(w, _)| w);
        for word in words.filter(|w| *w != TODAY && !page.reads.contains_key(*w)) {
            let hint = says::hint(word, page.reads.keys().map(String::as_str));
            said.push(says::UNKNOWN_WORD.with(&[("at", &at), ("word", word), ("hint", &hint)]));
        }
        let mut shown = serde_json::Map::new();
        for (name, read) in &page.reads {
            let Some(answer) = answers.get(name) else {
                continue;
            };
            let got = take::all(&read.take, answer, today);
            for value in read.take.keys() {
                let (got, wanted) = (&got[value], &expect[name][value]);
                if got != wanted {
                    let at = At::file(r.folder, "page.json").to(&[name, value]);
                    said.push(says::SAMPLE.with(&[("at", &at), ("got", got), ("wanted", wanted)]));
                }
            }
            shown.insert(name.clone(), got);
        }
        r.shown = Some(shown.into());
    }
    r.said.extend(said);
}
