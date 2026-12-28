//! `page.json`: what the app's page asks it, and the boards that show it
//! (contract, section 5). Here it is read and held against its samples.

use crate::json::{self, At};
use crate::says;
use crate::{chars, Reading};
use serde::de::value::MapAccessDeserializer;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Display;

type Map<T> = BTreeMap<String, T>;

/// What page.json takes of the samples, and the day it is in them.
const EXPECT: &str = "expect";
const TODAY: &str = "today";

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

/// A path, or a count, or a list.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Take {
    Path(String),
    Of(Of),
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Of {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list: Option<String>,
    /// Of each one in the list, by the name it gets.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub fields: Map<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<u32>,
    #[serde(default, rename = "where", skip_serializing_if = "Map::is_empty")]
    pub only: Map<Test>,
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Test {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Day>,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Day {
    Today,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Fact>,
    /// A value that is a list.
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
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Bytes,
    Seconds,
    Percent,
}

impl<'de> Deserialize<'de> for Take {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> serde::de::Visitor<'de> for Either {
            type Value = Take;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a path, a count or a list")
            }
            fn visit_str<E>(self, path: &str) -> Result<Take, E> {
                Ok(Take::Path(path.into()))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Take, A::Error> {
                Of::deserialize(MapAccessDeserializer::new(map)).map(Take::Of)
            }
        }
        d.deserialize_any(Either)
    }
}

impl Page {
    /// One of its tests is about the day it is.
    fn asks_the_day(&self) -> bool {
        let mut takes = self.reads.values().flat_map(|r| r.take.values());
        takes.any(|t| matches!(t, Take::Of(of) if of.only.values().any(|t| t.before.is_some())))
    }
}

/// `a.b` in a JSON answer, `.` for all of it. What is not there is nothing.
fn at<'a>(answer: &'a Value, path: &str) -> &'a Value {
    let words = path.split('.').filter(|w| !w.is_empty());
    words.fold(answer, |v, word| match v {
        Value::Array(all) => word
            .parse::<usize>()
            .ok()
            .and_then(|i| all.get(i))
            .unwrap_or(&Value::Null),
        _ => &v[word],
    })
}

impl Take {
    /// Its value in an answer. `today`: `2026-12-28`.
    pub fn of(&self, answer: &Value, today: &str) -> Value {
        let of = match self {
            Take::Path(path) => return at(answer, path).clone(),
            Take::Of(of) => of,
        };
        let path = of.count.as_ref().or(of.list.as_ref());
        let all = path.map(|p| at(answer, p)).and_then(Value::as_array);
        let Some(all) = all else {
            return Value::Null;
        };
        let left = all.iter().filter(|one| {
            let mut tests = of.only.iter();
            tests.all(|(path, test)| test.passes(at(one, path), today))
        });
        if of.count.is_some() {
            return left.count().into();
        }
        let first = of.first.map_or(usize::MAX, |n| n as usize);
        let field = |one: &Value| -> Value {
            let fields = of.fields.iter();
            fields
                .map(|(name, path)| (name.clone(), at(one, path).clone()))
                .collect::<serde_json::Map<_, _>>()
                .into()
        };
        left.take(first).map(field).collect::<Vec<_>>().into()
    }
}

impl Test {
    fn passes(&self, value: &Value, today: &str) -> bool {
        self.is.as_ref().is_none_or(|v| v == value)
            && self.not.as_ref().is_none_or(|v| v != value)
            && self.before.is_none_or(|Day::Today| {
                // `2026-12-28 10:00` and `2026-12-28T10:00Z` begin with the day.
                let day = value.as_str().and_then(|v| v.get(..10));
                day.is_some_and(|day| day < today)
            })
    }
}

/// The handler of `page.json`, an app's or a group's.
pub fn read(r: &mut Reading) {
    let file = At::file(r.folder, "page.json");
    let Some(page) = r.document::<Page>("page.json") else {
        return;
    };
    let mut say = |what: &says::Sentence, place: &[&str], gaps: &[(&str, &dyn Display)]| {
        let at = file.to(place);
        let mut all: Vec<(&str, &dyn Display)> = vec![("at", &at)];
        all.extend(gaps);
        r.said.push(what.with(&all));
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
                say(says::UNKNOWN_WORD, &[], &[("word", &word), ("hint", &"")]);
            }
        }
        r.page = Some(page);
        return;
    }
    let Some(app) = &r.app else { return };
    let mut no_such = |place: &[&str], what: &str, id: &str| {
        say(says::NO_SUCH, place, &[("place", &what), ("id", &id)]);
    };
    for (name, read) in &page.reads {
        let address = read.address.as_deref().unwrap_or("web");
        if !app.addresses.contains_key(address) {
            no_such(&["reads", name], "app.json, addresses,", address);
        }
        if let Some(key) = read
            .key
            .as_ref()
            .filter(|k| !app.secrets.contains_key(&k.secret))
        {
            no_such(&["reads", name, "key"], "app.json, secrets,", &key.secret);
        }
    }
    let known = |value: &str| {
        let (read, take) = value.split_once('.').unwrap_or((value, ""));
        page.reads
            .get(read)
            .is_some_and(|r| r.take.contains_key(take))
    };
    let facts = page.boards.iter().flat_map(|b| &b.facts).map(|f| &f.value);
    let rows = page.boards.iter().filter_map(|b| b.rows.as_ref());
    let values = facts.chain(rows).map(|v| ("boards", v));
    let version = page.running_version.iter().map(|v| ("runningVersion", v));
    for (place, value) in values.chain(version).filter(|(_, v)| !known(v)) {
        no_such(&[place], "reads", value);
    }
    if let Some(own) = page
        .own
        .as_ref()
        .filter(|a| !app.addresses.contains_key(*a))
    {
        no_such(&["own"], "app.json, addresses,", own);
    }
    if page.path.as_ref().is_some_and(|p| !chars::path(p)) {
        say(says::NOT_A, &["path"], &[("kind", &"a path like /admin")]);
    }
    for (name, read) in &page.reads {
        let place = ["reads", name, "get"];
        let mut must = |ok: bool, place: &[&str], kind: &str| {
            if !ok {
                say(says::NOT_A, place, &[("kind", &kind)]);
            }
        };
        // Its sample is a file of this name, beside `expect` and its `today`.
        let own = chars::id(name) && !matches!(name.as_str(), EXPECT | TODAY);
        let what = "a name like an id, and not expect or today";
        must(own, &["reads", name], what);
        must(chars::path(&read.get), &place, "a path like /api/stats");
        if let Some(key) = &read.key {
            let place = ["reads", name, "key"];
            must(
                chars::header(&key.header),
                &place,
                "in a header with a plain name",
            );
        }
        for (name, take) in &read.take {
            must(
                chars::word(name),
                &["reads", place[1], "take", name],
                "a name of letters, digits, _ and -",
            );
            let Take::Of(of) = take else { continue };
            let place = ["reads", place[1], "take", name];
            let one = of.count.is_some() != of.list.is_some();
            must(one, &place, "a count or a list, one of them");
            let plain = of.count.is_none() || of.first.is_none() && of.fields.is_empty();
            must(plain, &place, "a count without fields and first");
            let one = |t: &Test| {
                let tests = [t.is.is_some(), t.not.is_some(), t.before.is_some()];
                tests.iter().filter(|t| **t).count() == 1
            };
            let tests = of.only.values().all(one);
            must(tests, &place, "tests with one of is, not and before");
        }
    }
    if page.own.is_some() && !(page.boards.is_empty() && page.reads.is_empty()) {
        say(
            says::TOGETHER,
            &[],
            &[("one", &"own"), ("other", &"boards")],
        );
    }
    if page.own.is_none() && page.path.is_some() {
        say(says::MISSING, &[], &[("word", &"own")]);
    }
    if !page.reads.is_empty() {
        for file in page.reads.keys().map(String::as_str).chain([EXPECT]) {
            let file = format!("samples/{file}.json");
            if !r.tree.contains_key(&file) {
                say(says::MISSING, &["reads"], &[("word", &file)]);
            }
        }
    }
    r.page = Some(page);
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
        for (name, read) in &page.reads {
            let Some(answer) = answers.get(name) else {
                continue;
            };
            for (value, take) in &read.take {
                let got = take.of(answer, today);
                let wanted = &expect[name][value];
                if got != *wanted {
                    let at = At::file(r.folder, "page.json").to(&[name, value]);
                    said.push(says::SAMPLE.with(&[("at", &at), ("got", &got), ("wanted", wanted)]));
                }
            }
        }
    }
    r.said.extend(said);
}
