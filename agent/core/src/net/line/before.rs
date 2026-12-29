//! How talks began on `line/1`, the protocol of agent 0.50: one byte of length
//! and a name, then a first line of each talk's own, and an answer of its own
//! or none. Translated from and to `About` and its answers here, so nothing
//! else knows of it.
//!
//! Two newer agents never speak it, and nobody between them can make them
//! (net/SPEC.md, The protocol of a line).
//!
//! **Goes** with the other two `before.rs` when no computer runs 0.50 any more
//! (net/SPEC.md, Agent 0.50); `LINE_1` leaves `PROTOCOLS` with it.

use std::io;

use iroh::endpoint::{RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    about::{About, First, No, NoTalk, Said},
    held::gone,
};

pub(super) const LINE_1: &[u8] = b"line/1";
const NAME: usize = 32;
const FIRST: usize = 4096;
/// What a computer said first to an order.
const READY: &str = "order/1";

/// The first line of a visit, and of an app that asks the models.
#[derive(Serialize, Deserialize)]
struct Ask {
    app: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    computer: Option<String>,
}

/// And of a request to a computer's own models.
#[derive(Serialize, Deserialize)]
struct Model {
    kind: String,
}

/// The line a talk began with, where it had one.
fn first_line(about: &About) -> Option<Value> {
    let app = |app: &Option<String>| Ask {
        app: app.clone().unwrap_or_default(),
        computer: about.at.clone(),
    };
    let line = match about.talk.as_str() {
        "visit" => serde_json::to_value(app(&about.to)),
        "ask" => serde_json::to_value(app(&about.from)),
        "model" => serde_json::to_value(Model {
            kind: about.to.clone().unwrap_or_default(),
        }),
        _ => return None,
    };
    line.ok()
}

fn has_line(talk: &str) -> bool {
    first_line(&talk.into()).is_some()
}

fn read_first(talk: &str, line: &str) -> Option<About> {
    let mut about = About::from(talk);
    match talk {
        "visit" | "ask" => {
            let ask: Ask = serde_json::from_str(line).ok()?;
            let app = if talk == "visit" {
                &mut about.to
            } else {
                &mut about.from
            };
            *app = Some(ask.app);
            about.at = ask.computer;
        }
        "model" => about.to = Some(serde_json::from_str::<Model>(line).ok()?.kind),
        _ => {}
    }
    Some(about)
}

async fn line(rx: &mut RecvStream) -> io::Result<String> {
    let mut line = vec![];
    loop {
        let mut one = [0];
        rx.read_exact(&mut one).await.map_err(gone)?;
        if one == *b"\n" {
            return String::from_utf8(line).map_err(io::Error::other);
        }
        if line.len() == FIRST {
            return Err(io::ErrorKind::InvalidData.into());
        }
        line.push(one[0]);
    }
}

pub(super) async fn first(rx: &mut RecvStream) -> io::Result<First> {
    let mut length = [0];
    rx.read_exact(&mut length).await.map_err(gone)?;
    let length = usize::from(length[0]);
    if length == 0 {
        return Ok(First::Beat);
    }
    if length > NAME {
        return Ok(First::Unreadable);
    }
    let mut name = vec![0; length];
    rx.read_exact(&mut name).await.map_err(gone)?;
    let name = String::from_utf8(name).map_err(io::Error::other)?;
    let said = match has_line(&name) {
        true => line(rx).await?,
        false => String::new(),
    };
    let about = read_first(&name, &said).filter(About::fits);
    Ok(about.map_or(First::Unreadable, First::About))
}

/// What an answer of then means now.
fn meant(talk: &str, line: &str) -> Said {
    let no = |no| Said::No(NoTalk::said(no, ""));
    if talk == "run" {
        return match line {
            READY => Said::Ok,
            _ => no(No::Other),
        };
    }
    match line {
        r#""go""# => Said::Ok,
        r#""asking""# => Said::Wait,
        r#""asleep""# => no(No::Asleep),
        r#""gone""# | r#""silent""# => no(No::NotHere),
        r#""full""# => no(No::Busy),
        r#""refused""# => no(No::NotAllowed),
        _ => no(No::Other),
    }
}

/// And the other way round. `None` is what then was no answer: a talk began
/// without one, and ended without a word.
fn put(talk: &str, said: &Said) -> Option<&'static str> {
    Some(match (talk, said) {
        ("run", Said::Ok) => READY,
        ("visit" | "ask" | "model", Said::Ok) => r#""go""#,
        ("visit", Said::Wait) => r#""asking""#,
        ("visit" | "ask", Said::No(no)) => match no.no {
            Some(No::Asleep) => r#""asleep""#,
            Some(No::Busy) => r#""full""#,
            _ => r#""gone""#,
        },
        ("model", Said::No(no)) => match no.no {
            Some(No::NotAllowed) => r#""refused""#,
            _ => r#""silent""#,
        },
        _ => return None,
    })
}

pub(super) async fn ask(
    about: &About,
    (tx, rx): (&mut SendStream, &mut RecvStream),
    waited: &mut bool,
) -> Result<(), NoTalk> {
    let mut head = vec![about.talk.len() as u8];
    head.extend_from_slice(about.talk.as_bytes());
    let first = first_line(about);
    if let Some(first) = &first {
        head.extend_from_slice(format!("{first}\n").as_bytes());
    }
    tx.write_all(&head).await.map_err(NoTalk::silent)?;
    if first.is_none() && about.talk != "run" {
        return Ok(());
    }
    // It says `asking` once.
    for _ in 0..2 {
        let said = line(rx).await.map_err(NoTalk::silent)?;
        match meant(&about.talk, &said) {
            Said::Ok => return Ok(()),
            Said::Wait => *waited = true,
            Said::No(no) => return Err(no),
        }
    }
    Err(NoTalk::said(No::Other, ""))
}

pub(super) async fn answer(about: &About, tx: &mut SendStream, said: &Said) -> io::Result<()> {
    match put(&about.talk, said) {
        Some(line) => tx.write_all(format!("{line}\n").as_bytes()).await,
        None => Ok(()),
    }
    .map_err(gone)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines are those agent 0.50 writes and reads.
    #[test]
    fn a_talk_of_0_50_says_the_same_in_both() {
        let mut visit = About::from("visit");
        visit.to = Some("photos".into());
        let line = |about: &About| first_line(about).unwrap().to_string();
        assert_eq!(line(&visit), r#"{"app":"photos"}"#);
        visit.at = Some("3f".into());
        let mut ask = About::from("ask");
        ask.from = Some("notes".into());
        assert_eq!(line(&ask), r#"{"app":"notes"}"#);
        let mut model = About::from("model");
        model.to = Some("lemonade".into());
        assert_eq!(line(&model), r#"{"kind":"lemonade"}"#);
        for about in [visit, ask, model] {
            assert_eq!(read_first(&about.talk, &line(&about)), Some(about));
        }
        assert_eq!(read_first("run", ""), Some("run".into()));
        assert!(!has_line("link") && !has_line("run"));
        assert!(read_first("visit", "photos").is_none());
    }

    #[test]
    fn every_answer_of_0_50_has_its_own_and_no_other_is_a_yes() {
        let no = |no| Said::No(NoTalk::said(no, ""));
        for (talk, all) in [
            (
                "visit",
                vec![
                    Said::Ok,
                    Said::Wait,
                    no(No::Asleep),
                    no(No::NotHere),
                    no(No::Busy),
                ],
            ),
            ("ask", vec![Said::Ok, no(No::NotHere), no(No::Busy)]),
            ("model", vec![Said::Ok, no(No::NotAllowed), no(No::NotHere)]),
            ("run", vec![Said::Ok]),
        ] {
            for said in all {
                assert_eq!(meant(talk, put(talk, &said).unwrap()), said, "{talk}");
            }
        }
        for (talk, line) in [("visit", r#""soon""#), ("visit", READY), ("run", r#""go""#)] {
            assert_eq!(meant(talk, line), no(No::Other), "{talk} {line}");
        }
        // The word it does not know is still a no to it.
        assert_eq!(put("visit", &no(No::Unknown)), Some(r#""gone""#));
        assert_eq!(put("model", &no(No::Busy)), Some(r#""silent""#));
        assert_eq!(put("link", &Said::Ok), None);
        assert_eq!(put("run", &no(No::Unknown)), None);
    }
}
