//! A page on a terminal, with the answers of its samples: whoever writes a
//! folder sees what it shows, without the app and without a home.

use crate::page::{Fact, Page, Unit};
use serde_json::Value;

/// Rows of a list that are printed. The page shows all of them.
const ROWS: usize = 3;

impl Page {
    /// `shown`: what is taken of each answer, by read and value.
    pub fn drawn(&self, shown: &Value) -> Vec<String> {
        let value = |path: &str| {
            let (read, take) = path.split_once('.').unwrap_or((path, ""));
            &shown[read][take]
        };
        let list = |path: &str| value(path).as_array().map_or(&[][..], Vec::as_slice);
        let mut lines = Vec::new();
        for board in &self.boards {
            let front = if board.front {
                " (also on the first page of its place)"
            } else {
                ""
            };
            lines.push(format!("  {}{front}", board.title));
            let names = board.facts.iter().map(|f| f.name.chars().count());
            let wide = names.max().unwrap_or(0);
            for fact in &board.facts {
                let is = value(&fact.value);
                let warns = if warns(fact, is) { ", and warns" } else { "" };
                let is = written(is, fact.unit);
                lines.push(format!("    {:wide$}  {is}{warns}", fact.name));
            }
            for line in &board.lines {
                let rows = list(&line.rows);
                let number = |row: &Value| row[&line.value].is_number() && !row[&line.at].is_null();
                let of = rows.iter().filter(|r| number(r)).count();
                let last = rows.iter().find(|r| number(r));
                let last = last.map_or("nothing".into(), |r| written(&r[&line.value], line.unit));
                lines.push(format!("    {}: a chart of {of}, one is {last}", line.name));
            }
            let rows = board.rows.as_deref().map_or(&[][..], list);
            for row in rows.iter().take(ROWS) {
                let words = ["title", "text", "value"].map(|w| &row[w]);
                let words = words.into_iter().filter(|w| !w.is_null());
                let words: Vec<_> = words.map(|w| written(w, None)).collect();
                lines.push(format!("    - {}", words.join(", ")));
            }
            if rows.len() > ROWS {
                lines.push(format!("    - and {} more", rows.len() - ROWS));
            }
            lines.extend(board.text.iter().map(|t| format!("    {t}")));
        }
        lines
    }
}

fn warns(fact: &Fact, is: &Value) -> bool {
    let above = fact.warn_above.zip(is.as_f64());
    above.is_some_and(|(most, is)| is > most)
}

fn written(value: &Value, unit: Option<Unit>) -> String {
    let unit = match unit {
        None => "",
        Some(Unit::Bytes) => " bytes",
        Some(Unit::Seconds) => " s",
        Some(Unit::Percent) => " %",
        Some(Unit::Ms) => " ms",
        Some(Unit::Mbps) => " Mbps",
    };
    match value {
        Value::Null => "nothing".into(),
        Value::Bool(true) => "Yes".into(),
        Value::Bool(false) => "No".into(),
        Value::String(text) => text.clone(),
        other => format!("{other}{unit}"),
    }
}
