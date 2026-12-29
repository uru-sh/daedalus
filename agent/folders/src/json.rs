//! A file of a folder as strict types, with every mistake told at once: a word
//! that is wrong is set aside and the rest is read on.

use crate::says::{self, hint};
use crate::{chars, MANY};
use serde::de::{DeserializeOwned, Error, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use serde_json::{Map, Value};
use serde_path_to_error::Segment;
use std::collections::BTreeSet;
use std::fmt::Display;

/// Where a mistake is: a file, and the place in it.
#[derive(Clone, Debug)]
pub struct At {
    /// `notes/app.json`
    pub file: String,
    pub place: Vec<String>,
}

impl At {
    pub fn file(folder: &str, file: &str) -> Self {
        Self {
            file: format!("{folder}/{file}"),
            place: Vec::new(),
        }
    }
    pub fn to(&self, words: &[&str]) -> Self {
        let mut at = self.clone();
        at.place.extend(words.iter().map(|w| w.to_string()));
        at
    }
}
impl Display for At {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.place.is_empty() {
            true => f.write_str(&self.file),
            false => write!(f, "{}, {}", self.file, self.place.join(".")),
        }
    }
}

/// The text as JSON; a word said twice is refused, which serde_json lets pass.
pub fn parse(at: &At, bytes: &[u8], said: &mut Vec<String>) -> Option<Value> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        said.push(says::NOT_TEXT.with(&[("at", at)]));
        return None;
    };
    match serde_json::from_str::<Once>(text) {
        Ok(Once(value)) => Some(value),
        Err(why) => {
            let why = why.to_string();
            let twice = why.strip_prefix(TWICE).and_then(|w| w.split_once('\n'));
            said.push(match twice {
                Some((word, _)) => says::TWICE.with(&[("at", at), ("word", &word)]),
                None => says::NOT_JSON.with(&[("at", at), ("why", &why)]),
            });
            None
        }
    }
}

/// A person can read every text in it, and it is one line, but where `lines`
/// says that it may be more.
pub fn seen(at: &At, value: &Value, lines: fn(&[String]) -> bool, said: &mut Vec<String>) {
    match value {
        Value::String(text) if !chars::seen(text, lines(&at.place)) => {
            said.push(says::UNSEEN.with(&[("at", at)]));
        }
        Value::Array(all) => all.iter().for_each(|v| seen(at, v, lines, said)),
        Value::Object(all) => {
            for (key, v) in all {
                if !chars::seen(key, false) {
                    said.push(says::UNSEEN.with(&[("at", at)]));
                }
                seen(&at.to(&[key]), v, lines, said);
            }
        }
        _ => {}
    }
}

/// JSON that is this type, or all that keeps it from being one.
pub fn read<T: DeserializeOwned>(at: &At, mut value: Value, said: &mut Vec<String>) -> Option<T> {
    let before = said.len();
    // What was set aside, so that it is not missed as well.
    let mut aside: BTreeSet<Vec<String>> = BTreeSet::new();
    loop {
        let error = match serde_path_to_error::deserialize::<_, T>(value.clone()) {
            Ok(all) => return (said.len() == before).then_some(all),
            Err(error) => error,
        };
        // Each one is another reading of the whole file.
        if said.len() - before > MANY {
            return None;
        }
        let mut path: Vec<String> = Vec::new();
        for segment in error.path().iter() {
            match segment {
                Segment::Map { key } => path.push(key.clone()),
                Segment::Enum { variant } => path.push(variant.clone()),
                // One of a list: the list is what is wrong, and is set aside.
                Segment::Seq { .. } | Segment::Unknown => break,
            }
        }
        let why = error.inner().to_string();
        let quoted: Vec<&str> = why.split('`').skip(1).step_by(2).collect();
        let place = |path: &[String]| At {
            file: at.file.clone(),
            place: at.place.iter().chain(path).cloned().collect(),
        };
        if why.starts_with("unknown field") {
            let word = quoted[0];
            if path.last().is_some_and(|last| last == word) {
                path.pop();
            }
            let hint = hint(word, quoted[1..].iter().copied());
            said.push(says::UNKNOWN_WORD.with(&[
                ("at", &place(&path)),
                ("word", &word),
                ("hint", &hint),
            ]));
            path.push(word.into());
        } else if why.starts_with("missing field") {
            let mut field = path.clone();
            field.push(quoted[0].into());
            if !aside.contains(&field) {
                said.push(says::MISSING.with(&[("at", &place(&path)), ("word", &quoted[0])]));
            }
        } else if why.starts_with("unknown variant") {
            let choices = quoted[1..].join(", ");
            said.push(says::NOT_ONE_OF.with(&[
                ("at", &place(&path)),
                ("word", &quoted[0]),
                ("choices", &choices),
                ("hint", &hint(quoted[0], quoted[1..].iter().copied())),
            ]));
        } else {
            let kind = kind(&why);
            said.push(says::NOT_A.with(&[("at", &place(&path)), ("kind", &kind)]));
        }
        // The rest of the file still has something to say, unless this was it.
        if path.is_empty() || !take_out(&mut value, &path) {
            return None;
        }
        aside.insert(path);
    }
}

fn take_out(value: &mut Value, path: &[String]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };
    let parent = parents.iter().try_fold(value, |v, key| v.get_mut(key));
    let parent = parent.and_then(Value::as_object_mut);
    parent.is_some_and(|all| all.remove(last).is_some())
}

/// What serde expected, for a person.
fn kind(why: &str) -> String {
    let expected = why.rsplit_once("expected ").map_or(why, |(_, e)| e);
    match expected {
        "a string" | "a borrowed string" => "a text",
        "a boolean" => "true or false",
        "a sequence" => "a list of texts",
        "a map" => "a group of words in { }",
        e if e.starts_with("struct ") => "a group of words in { }",
        "a nonzero u16" => "a port, from 1 to 65535",
        "u16" => "a whole number, 65535 at most",
        "u32" | "u64" | "a nonzero u32" => "a whole number, 1 or more",
        other => other,
    }
    .into()
}

const TWICE: &str = "twice ";

/// JSON in which every word is said once.
struct Once(Value);
impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Value;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("JSON")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut all = Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    if all.contains_key(&key) {
                        return Err(A::Error::custom(format!("{TWICE}{key}\n")));
                    }
                    let Once(value) = map.next_value()?;
                    all.insert(key, value);
                }
                Ok(all.into())
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut all = Vec::new();
                while let Some(Once(value)) = seq.next_element()? {
                    all.push(value);
                }
                Ok(all.into())
            }
            fn visit_str<E>(self, v: &str) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
                Ok(v.into())
            }
            fn visit_unit<E>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
        }
        d.deserialize_any(Any).map(Once)
    }
}

/// A word whose value may be `null`: it was said, and serde would lose it.
pub fn given<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}
