//! What is there for a time. The list is `temporary.json` at the root of a
//! repository: what it is, where, why, and the day it must be gone. A comment
//! that calls something temporary is in a file the list names.
//!
//! Two questions, kept apart. Whether the list is right depends on the commit
//! alone, so it is a rule like the others and may stop a change. Whether a day
//! has come depends on the clock: `ended` says it, and it stops nobody's
//! landing (.claude/rules/knowledge.md, "What must go").

use std::collections::{BTreeMap, BTreeSet};

use crate::exceptions::Files;
use crate::knowledge::{is_day, regex, there, waits, Tree};
use crate::read::split;

pub const LIST: &str = "temporary.json";

struct Row {
    what: String,
    /// The file or folder that goes, or that changes.
    place: String,
    why: String,
    /// `YYYY-MM-DD`: from this day on the check fails.
    until: String,
}

/// The rows, or what is wrong with the file. No file: nothing is temporary.
fn rows(tree: &Tree) -> Result<Vec<Row>, String> {
    if !tree.repo.files.contains(LIST) {
        return Ok(Vec::new());
    }
    let all: Vec<BTreeMap<String, String>> =
        serde_json::from_str(&tree.repo.text(LIST)).map_err(|e| e.to_string())?;
    let row = |mut row: BTreeMap<String, String>| {
        let mut take = |name| row.remove(name).ok_or(format!("a row without \"{name}\""));
        let one = Row {
            what: take("what")?,
            place: take("where")?,
            why: take("why")?,
            until: take("until")?,
        };
        match row.pop_first() {
            Some((name, _)) => Err(format!("\"{name}\" is no word of these rows")),
            None => Ok(one),
        }
    };
    all.into_iter().map(row).collect()
}

pub fn temporary(tree: &Tree) -> Files {
    let mut found = Files::new();
    let rows = rows(tree).unwrap_or_else(|wrong| {
        found.entry(LIST.into()).or_default().add(1, &wrong);
        Vec::new()
    });
    // Git lists no link to a folder.
    let link = |place: &str| tree.repo.root.join(place).is_symlink();
    let mut names = BTreeSet::new();
    for (i, row) in rows.iter().enumerate() {
        let wrong = if [&row.what, &row.why].iter().any(|t| t.trim().is_empty()) {
            "it says nothing"
        } else if !names.insert(&row.what) {
            "the same thing twice"
        } else if row.place.is_empty() || !(there(&tree.repo, &row.place) || link(&row.place)) {
            "nothing is there: delete the row, or say where it went"
        } else if !is_day(&row.until) {
            "until a day that does not exist"
        } else {
            continue;
        };
        let what = format!("{wrong}: {} ({}, {})", row.what, row.place, row.until);
        found.entry(LIST.into()).or_default().add(i + 1, &what);
    }

    // Said first in a sentence with a mark after it, or in capitals. Not "a temporary file".
    let mark = regex(r"(?:^|[.!?])\W*Temporary\s*[,:(]|\bTEMPORARY\b");
    let named = |file: &str| {
        rows.iter().any(|r| {
            let folder = r.place.trim_end_matches('/');
            file == folder || file.starts_with(&format!("{folder}/"))
        })
    };
    for file in tree.repo.files.iter().filter(|f| !named(f)) {
        let text = tree.repo.text(file);
        let Some(split) = split(file, &text) else {
            continue;
        };
        for (i, line) in split.comments.lines().enumerate() {
            if mark.is_match(line) {
                found.entry(file.clone()).or_default().add(i + 1, line);
            }
        }
    }
    found
}

/// What should be gone by `today`: rows of the list, and waits for a day.
pub fn ended(tree: &Tree) -> Vec<String> {
    let over = |day: &str| is_day(day) && day <= tree.today.as_str();
    let mut said: Vec<_> = (rows(tree).unwrap_or_default().iter())
        .filter(|r| over(&r.until))
        .map(|r| format!("{} since {}: {} ({})", LIST, r.until, r.what, r.place))
        .collect();
    for (file, line, day) in waits(tree) {
        if over(&day) {
            said.push(format!("{file}:{line} since {day}"));
        }
    }
    said
}
