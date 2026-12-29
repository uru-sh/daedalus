//! How every talk begins (net/SPEC.md): an `About`, and an answer to it. Both
//! are two bytes of length and that much JSON.
//!
//! What this version does not know never counts as a yes: an unknown talk is
//! answered `unknown`, and an answer that is not plainly `ok` is a no.

use std::fmt;
use std::io;
use std::time::Duration;

use iroh::endpoint::{RecvStream, SendStream};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::time::timeout;

use super::{
    held::{gone, Held},
    runtime,
    stream::Stream,
};

/// The longest `About` and the longest answer, in bytes.
const MAX: usize = 4096;
/// The longest name of a talk, and of what it is for.
const TALK: usize = 32;
const NAMED: usize = 256;
/// The longest sentence of a no, in letters: more is cut off.
const WHY: usize = 300;
/// How often the other side may say that it is still being asked.
const WAITS: usize = 8;
/// How long an answer may take to go out.
const SAY: Duration = Duration::from_secs(5);

/// What a talk is for. Fields nobody here knows are skipped: one that has to
/// be understood comes with a talk of another name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub talk: String,
    /// The thing it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The thing that asks, in the word of the computer it runs on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The computer `to` is on, where that is not the one asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

impl From<&str> for About {
    fn from(talk: &str) -> Self {
        Self {
            talk: talk.into(),
            ..Self::default()
        }
    }
}

impl About {
    pub(super) fn fits(&self) -> bool {
        let letter = |c: u8| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'/');
        let named = [&self.to, &self.from, &self.at];
        (1..=TALK).contains(&self.talk.len())
            && self.talk.bytes().all(letter)
            && named.into_iter().flatten().all(|n| n.len() <= NAMED)
    }
}

/// Why there is no talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum No {
    /// The other side does not know this talk.
    Unknown,
    /// What it is for is not there, or not for the one who asks.
    NotHere,
    /// Its owner does not allow it.
    NotAllowed,
    /// The computer it is on does not answer.
    Asleep,
    /// Too many at once.
    Busy,
    /// A reason of a newer version, or an answer that is none.
    #[serde(other)]
    Other,
}

/// A talk that did not begin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoTalk {
    /// `None`: the other side said nothing, or the line ended.
    pub no: Option<No>,
    /// For a person; may be empty.
    pub why: String,
}
impl NoTalk {
    pub(super) fn said(no: No, why: &str) -> Self {
        let why = crate::joining::visible(why).chars().take(WHY).collect();
        Self { no: Some(no), why }
    }
    pub(super) fn silent(why: impl fmt::Display) -> Self {
        Self {
            no: None,
            why: why.to_string(),
        }
    }
}
impl fmt::Display for NoTalk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.no {
            Some(No::Unknown) => "the other computer does not know this talk",
            Some(No::NotHere) => "not there",
            Some(No::NotAllowed) => "not allowed",
            Some(No::Asleep) => "its computer does not answer",
            Some(No::Busy) => "too many at once",
            Some(No::Other) => "refused",
            None => "no answer",
        })?;
        match self.why.as_str() {
            "" => Ok(()),
            why => write!(f, " ({why})"),
        }
    }
}
impl std::error::Error for NoTalk {}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Answer {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ok: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    wait: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    no: Option<No>,
    #[serde(skip_serializing_if = "String::is_empty")]
    why: String,
}

/// An answer, understood.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Said {
    Ok,
    Wait,
    No(NoTalk),
}
impl Said {
    /// Yes to nothing but a plain yes.
    fn read(answer: Option<Answer>) -> Self {
        match answer {
            Some(Answer {
                no: Some(no), why, ..
            }) => Self::No(NoTalk::said(no, &why)),
            Some(Answer {
                ok: true,
                wait: false,
                ..
            }) => Self::Ok,
            Some(Answer {
                ok: false,
                wait: true,
                ..
            }) => Self::Wait,
            _ => Self::No(NoTalk::said(
                No::Other,
                "an answer this version cannot read",
            )),
        }
    }
}

/// The first thing on a stream the other side opened.
pub(super) enum First {
    About(About),
    /// The other side asks only whether anybody is there.
    Beat,
    /// Nothing this version can read.
    Unreadable,
}

pub(super) fn framed(what: &impl Serialize) -> io::Result<Vec<u8>> {
    let text = serde_json::to_vec(what)?;
    let length = u16::try_from(text.len()).ok().filter(|_| text.len() <= MAX);
    let length = length.ok_or(io::ErrorKind::InvalidInput)?;
    Ok([&length.to_be_bytes(), text.as_slice()].concat())
}

/// `Ok(None)`: something that is no `T`, or too long. The length 0 is not for
/// here.
async fn read<T: DeserializeOwned>(length: usize, rx: &mut RecvStream) -> io::Result<Option<T>> {
    if !(1..=MAX).contains(&length) {
        return Ok(None);
    }
    let mut text = vec![0; length];
    rx.read_exact(&mut text).await.map_err(gone)?;
    Ok(serde_json::from_slice(&text).ok())
}

async fn length(rx: &mut RecvStream) -> io::Result<usize> {
    let mut length = [0; 2];
    rx.read_exact(&mut length).await.map_err(gone)?;
    Ok(usize::from(u16::from_be_bytes(length)))
}

pub(super) async fn first(rx: &mut RecvStream) -> io::Result<First> {
    let length = length(rx).await?;
    if length == 0 {
        return Ok(First::Beat);
    }
    let about = read::<About>(length, rx).await?.filter(About::fits);
    Ok(about.map_or(First::Unreadable, First::About))
}

/// Says what the talk is for and hears the answer; `waited` once the other
/// side said that it is asking.
pub(super) async fn ask(
    about: &About,
    (tx, rx): (&mut SendStream, &mut RecvStream),
    waited: &mut bool,
) -> Result<(), NoTalk> {
    let text = framed(about).map_err(NoTalk::silent)?;
    tx.write_all(&text).await.map_err(NoTalk::silent)?;
    answered(rx, waited).await
}

/// The answer, once whoever knows was asked.
pub(super) async fn answered(rx: &mut RecvStream, waited: &mut bool) -> Result<(), NoTalk> {
    for _ in 0..=WAITS {
        let length = length(rx).await.map_err(NoTalk::silent)?;
        let answer = read(length, rx).await.map_err(NoTalk::silent)?;
        match Said::read(answer) {
            Said::Ok => return Ok(()),
            Said::Wait => *waited = true,
            Said::No(no) => return Err(no),
        }
    }
    Err(NoTalk::said(No::Other, "it only says that it waits"))
}

pub(super) async fn answer(tx: &mut SendStream, said: &Said) -> io::Result<()> {
    let mut answer = Answer::default();
    match said {
        Said::Ok => answer.ok = true,
        Said::Wait => answer.wait = true,
        Said::No(no) => {
            (answer.no, answer.why) = (Some(no.no.unwrap_or(No::Other)), no.why.clone());
        }
    }
    tx.write_all(&framed(&answer)?).await.map_err(gone)
}

/// A talk the other side wants to begin. Without an answer it hears none.
pub struct Asked {
    pub about: About,
    pub(super) held: Held,
    pub(super) tx: SendStream,
    pub(super) rx: RecvStream,
}
impl Asked {
    /// Go on: what follows is the talk's own.
    pub fn yes(mut self) -> io::Result<Stream> {
        self.say(&Said::Ok)?;
        Ok(Stream::new(self.held, self.tx, self.rx))
    }

    /// Whoever knows is being asked.
    pub fn wait(&mut self) -> io::Result<()> {
        self.say(&Said::Wait)
    }

    pub fn no(mut self, no: No, why: &str) {
        if self.say(&Said::No(NoTalk::said(no, why))).is_ok() {
            let _ = self.tx.finish();
        }
    }

    pub fn held(&self) -> &Held {
        &self.held
    }

    fn say(&mut self, said: &Said) -> io::Result<()> {
        // It waits for no answer.
        if self.held.old() {
            return Ok(());
        }
        let runtime = runtime().map_err(io::Error::other)?;
        let said = runtime.block_on(async { timeout(SAY, answer(&mut self.tx, said)).await });
        said.unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Said {
        Said::read(serde_json::from_str(text).ok())
    }

    #[test]
    fn only_a_plain_yes_is_one() {
        assert_eq!(said(r#"{"ok": true}"#), Said::Ok);
        assert_eq!(said(r#"{"ok": true, "since": 7}"#), Said::Ok);
        assert_eq!(said(r#"{"wait": true}"#), Said::Wait);
        let no = |text: &str| match said(text) {
            Said::No(no) => no.no.unwrap(),
            other => panic!("{text}: {other:?}"),
        };
        assert_eq!(no(r#"{"no": "busy", "why": "x"}"#), No::Busy);
        assert_eq!(no(r#"{"no": "on_holiday"}"#), No::Other);
        assert_eq!(no(r#"{"no": "not_here", "ok": true}"#), No::NotHere);
        for text in [
            "{}",
            "[]",
            "yes",
            r#"{"ok": false}"#,
            r#"{"ok": "true"}"#,
            r#"{"ok": 1}"#,
            r#"{"ok": true, "wait": true}"#,
            r#"{"no": 7, "ok": true}"#,
        ] {
            assert_eq!(no(text), No::Other, "{text}");
        }
        // A person reads it: nothing hidden, and not a book.
        let long = NoTalk::said(No::Busy, &format!("a\u{202e}b\n{}", "x".repeat(999)));
        assert!(long.why.chars().count() <= WHY, "{}", long.why);
        assert!(!long.why.contains(['\u{202e}', '\n']), "{}", long.why);
    }

    #[test]
    fn what_a_talk_is_for_has_its_limits() {
        let read = |text: &str| serde_json::from_str::<About>(text).ok().filter(About::fits);
        let about = read(r#"{"talk": "visit/2", "to": "app", "urgency": "now"}"#).unwrap();
        assert_eq!(
            (about.talk.as_str(), about.to.as_deref()),
            ("visit/2", Some("app"))
        );
        for text in [
            r#"{}"#,
            r#"{"talk": ""}"#,
            r#"{"talk": "Visit"}"#,
            r#"{"talk": 1}"#,
        ] {
            assert!(read(text).is_none(), "{text}");
        }
        let long = |talk: usize, to: usize| About {
            talk: "a".repeat(talk),
            to: Some("ü".repeat(to)),
            ..About::default()
        };
        assert!(long(TALK, NAMED / 2).fits());
        assert!(!long(TALK + 1, 1).fits());
        assert!(!long(1, NAMED / 2 + 1).fits());
        // What goes out is as small as SPEC.md writes it.
        let text = framed(&About::from("link")).unwrap();
        assert_eq!(text, b"\x00\x0f{\"talk\":\"link\"}");
    }
}
