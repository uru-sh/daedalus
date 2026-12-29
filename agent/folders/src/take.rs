//! What of an app's answer leaves the app: only what `take` of page.json names,
//! and only so much of it. The app is not trusted, so a value is a text, a
//! number, yes or no, or nothing; a list is of those; and none is long. It is
//! taken where the answer is read: beside the app's key on a server
//! (agent/edge/src/modules.rs), else in the home (agent/src/controller).

use crate::json::given;
use serde::de::value::MapAccessDeserializer;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

type Map<T> = BTreeMap<String, T>;

/// Of a list, where it does not say, and the most it may say.
const FIRST: u32 = 20;
pub const MOST: u32 = 200;
/// Characters of a text.
const LONG: usize = 200;

/// A path, or a count, or a list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Take {
    Path(String),
    Of(Of),
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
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
/// `null` is a value here too: of what is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Test {
    #[serde(
        default,
        deserialize_with = "given",
        skip_serializing_if = "Option::is_none"
    )]
    pub is: Option<Value>,
    #[serde(
        default,
        deserialize_with = "given",
        skip_serializing_if = "Option::is_none"
    )]
    pub not: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Day>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Day {
    Today,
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

/// One value, as a page may have it: a group or a list is not one.
fn one(value: &Value) -> Value {
    match value {
        Value::String(text) => {
            let shown = |c: char| if c.is_control() { ' ' } else { c };
            let mut left = text.chars().map(shown);
            let mut text: String = left.by_ref().take(LONG).collect();
            if left.next().is_some() {
                text.push('…');
            }
            text.into()
        }
        Value::Object(_) | Value::Array(_) => Value::Null,
        plain => plain.clone(),
    }
}

impl Take {
    /// Its value in an answer. `today`: `2026-12-28`.
    pub fn of(&self, answer: &Value, today: &str) -> Value {
        let of = match self {
            Take::Path(path) => return one(at(answer, path)),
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
        let field = |row: &Value| -> Value {
            let fields = of.fields.iter();
            fields
                .map(|(name, path)| (name.clone(), one(at(row, path))))
                .collect::<serde_json::Map<_, _>>()
                .into()
        };
        let first = of.first.unwrap_or(FIRST).min(MOST) as usize;
        left.take(first).map(field).collect::<Vec<_>>().into()
    }

    /// It is about the day it is.
    pub fn asks_the_day(&self) -> bool {
        matches!(self, Take::Of(of) if of.only.values().any(|t| t.before.is_some()))
    }

    /// The names each one of its list has, where it is a list.
    pub fn fields(&self) -> Option<&Map<String>> {
        match self {
            Take::Of(of) if of.list.is_some() => Some(&of.fields),
            _ => None,
        }
    }
}

/// All that is taken of one answer, by name.
pub fn all(takes: &Map<Take>, answer: &Value, today: &str) -> Value {
    let all = takes.iter();
    all.map(|(name, take)| (name.clone(), take.of(answer, today)))
        .collect::<serde_json::Map<_, _>>()
        .into()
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn take(take: Value, answer: &Value) -> Value {
        let take: Take = serde_json::from_value(take).unwrap();
        take.of(answer, "2026-12-28")
    }

    #[test]
    fn a_group_never_leaves_whole() {
        let answer = json!({"who": {"mail": "a@b"}, "all": [{"who": {"mail": "a@b"}, "n": 1}]});
        assert_eq!(take(json!("who"), &answer), Value::Null);
        assert_eq!(take(json!("."), &answer), Value::Null);
        assert_eq!(take(json!("all"), &answer), Value::Null);
        let list = json!({"list": "all", "fields": {"title": "who", "value": "n"}});
        assert_eq!(take(list, &answer), json!([{"title": null, "value": 1}]));
    }

    #[test]
    fn what_an_app_says_is_never_long() {
        let answer = json!({"text": "é".repeat(5000), "all": vec![json!({"n": 1}); 5000]});
        let text = take(json!("text"), &answer);
        assert_eq!(text.as_str().unwrap().chars().count(), LONG + 1);
        let list = |first: Value| {
            let mut of = json!({"list": "all", "fields": {"n": "n"}});
            if !first.is_null() {
                of["first"] = first;
            }
            take(of, &answer).as_array().unwrap().len()
        };
        assert_eq!(list(Value::Null), FIRST as usize);
        assert_eq!(list(json!(u32::MAX)), MOST as usize);
    }

    #[test]
    fn nothing_unseen_comes_through() {
        assert_eq!(take(json!("a"), &json!({"a": "x\u{1b}[2J\ny"})), "x [2J y");
    }

    #[test]
    fn a_test_can_ask_for_nothing() {
        let answer = json!([{"error": null}, {"error": "no line"}, {}]);
        let count = |test: Value| take(json!({"count": ".", "where": {"error": test}}), &answer);
        assert_eq!(count(json!({"is": null})), 2);
        assert_eq!(count(json!({"not": null})), 1);
    }
}
