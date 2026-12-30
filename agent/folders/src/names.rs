//! The names a value may hold: `@app.url@`, in a variable or in the text of a
//! file. The list is closed (contract, section 4), and there is no condition,
//! no loop and no default.

use crate::app::App;
use crate::json::At;
use crate::offers;
use crate::says::{self, hint};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part<'a> {
    Text(&'a str),
    /// What is between the two `@`.
    Name(&'a str),
}

/// A letter first, so that `a@b.c` and `@@` stay what they are.
pub fn parts(text: &str) -> Vec<Part<'_>> {
    let mut all = Vec::new();
    let (mut from, mut at) = (0, 0);
    while let Some(open) = text[at..].find('@').map(|i| at + i) {
        let rest = &text[open + 1..];
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && !"._-".contains(c));
        match end.filter(|e| rest[*e..].starts_with('@')) {
            Some(end) if rest.starts_with(|c: char| c.is_ascii_alphabetic()) => {
                if from < open {
                    all.push(Part::Text(&text[from..open]));
                }
                all.push(Part::Name(&rest[..end]));
                at = open + end + 2;
                from = at;
            }
            _ => at = open + 1,
        }
    }
    if from < text.len() {
        all.push(Part::Text(&text[from..]));
    }
    all
}

/// The names in a text, in order.
pub fn all(text: &str) -> impl Iterator<Item = &str> {
    parts(text).into_iter().filter_map(|p| match p {
        Part::Name(name) => Some(name),
        Part::Text(_) => None,
    })
}

/// The ones with no part of their own.
const PLAIN: [&str; 5] = [
    "app.url",
    "app.host",
    "home.name",
    "home.timezone",
    "home.proxy",
];

/// Every name in `text` is one this app has. `file`: it is the text of a file,
/// and these are the needs that are always met where it is read.
pub fn check(app: &App, at: &At, text: &str, file: Option<&[&str]>, said: &mut Vec<String>) {
    for name in all(text) {
        if let Some(why) = refusal(app, at, name, file) {
            said.push(why);
        }
    }
}

fn refusal(app: &App, at: &At, name: &str, file: Option<&[&str]>) -> Option<String> {
    let nothing = |place: &str, id: &str| {
        Some(says::NOTHING.with(&[("at", at), ("name", &name), ("place", &place), ("id", &id)]))
    };
    let off = || file.map(|_| says::CAN_BE_OFF.with(&[("at", at), ("name", &name)]));
    let words: Vec<&str> = name.split('.').collect();
    match words[..] {
        ["app", "url" | "host"] | ["home", "proxy"] => match app.addresses.get("web") {
            None => nothing("addresses", "web"),
            Some(_) => None,
        },
        ["home", "name" | "timezone"] => None,
        ["part", run, "host"] => match app.runs.contains_key(run) {
            true => None,
            false => nothing("runs", run),
        },
        ["setting", id] => match app.settings.contains_key(id) {
            true => None,
            false => nothing("settings", id),
        },
        ["secret", id] => match app.secrets.get(id) {
            None => nothing("secrets", id),
            Some(s) if s.optional => off(),
            Some(_) => None,
        },
        ["need", offer, ref field @ ..] => {
            let Some(need) = app.needs.get(offer) else {
                return nothing("needs", offer);
            };
            let gives = offers::gives(offer);
            let given = match field {
                [field] => gives.contains(field),
                [also, "name"] => need.also.iter().any(|a| a == also),
                _ => false,
            };
            if !given {
                let whole: Vec<_> = gives.iter().map(|g| format!("need.{offer}.{g}")).collect();
                return no_such(at, name, whole.iter().map(String::as_str));
            }
            match need.optional {
                Some(_) if !file.is_some_and(|met| met.contains(&offer)) => off(),
                _ => None,
            }
        }
        _ => no_such(at, name, PLAIN),
    }
}

fn no_such<'a>(at: &At, name: &str, names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let hint = hint(name, names);
    Some(says::NO_SUCH_NAME.with(&[("at", at), ("name", &name), ("hint", &hint)]))
}
