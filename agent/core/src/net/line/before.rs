//! The two protocols of before.
//!
//! `line/2`, of agent 0.51, has the link whole in one talk, and nothing else of the line differs.
//!
//! How talks begin on `line/1`, the protocol of agent 0.50: one byte of length
//! and a name, and no answer. That agent knows two talks and drops every other
//! without a word. So no other is said to it: whoever wants one hears `unknown`
//! at once, and goes the way it went before there were such talks.
//!
//! Two newer agents never speak it, and nobody between them can make them
//! (net/SPEC.md, The protocol of a line).
//!
//! **Goes** with the other `before.rs` when no computer runs 0.50 or 0.51
//! any more (net/SPEC.md, Agents 0.50 and 0.51); both leave `PROTOCOLS` with it.

use std::io;

use iroh::endpoint::{RecvStream, SendStream};

use super::{
    about::{About, First, No, NoTalk},
    held::{gone, Held},
};

pub(super) const LINE_2: &[u8] = b"line/2";
pub(super) const LINE_1: &[u8] = b"line/1";
const TALKS: [&str; 2] = ["link", "sessions"];
/// The longest name it writes.
const NAME: usize = 32;

impl Held {
    /// Whether the other side is agent 0.50.
    pub fn old(&self) -> bool {
        self.connection.alpn() == LINE_1
    }

    /// Whether the link is one talk here, as over TCP, and not a talk for each message.
    pub fn whole_link(&self) -> bool {
        self.old() || self.connection.alpn() == LINE_2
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
    let known = TALKS.iter().find(|talk| talk.as_bytes() == name);
    Ok(known.map_or(First::Unreadable, |talk| First::About((*talk).into())))
}

pub(super) async fn ask(about: &About, tx: &mut SendStream) -> Result<(), NoTalk> {
    let name = about.talk.as_str();
    if !TALKS.contains(&name) {
        return Err(NoTalk::said(No::Unknown, ""));
    }
    let head = [&[name.len() as u8], name.as_bytes()].concat();
    tx.write_all(&head).await.map_err(NoTalk::silent)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};

    use super::super::{
        runtime,
        tests::{side, talk_of, NEW},
    };
    use super::*;

    /// The other end speaks as agent 0.50 does, in either part.
    #[test]
    fn an_agent_of_0_50_has_its_two_talks_and_is_asked_for_no_other() {
        for (calls, answers) in [(NEW, &[LINE_1][..]), (&[LINE_1][..], NEW)] {
            let (a, b) = (side(calls), side(answers).answering());
            let held = a.call(&b).unwrap();
            assert_eq!(held.protocol(), "line/1");
            let theirs = b.heard().unwrap();
            let talks = theirs.talks().unwrap();
            for name in TALKS {
                let mut here = talk_of(&held, name).unwrap();
                here.write_all(b"hello").unwrap();
                let asked = talks.recv().unwrap();
                assert_eq!(asked.about, name.into());
                let mut heard = [0; 5];
                asked.yes().unwrap().read_exact(&mut heard).unwrap();
                assert_eq!(&heard, b"hello");
            }
            let began = Instant::now();
            for name in ["visit", "ask", "model", "run", "link/2"] {
                for held in [&held, &theirs] {
                    let no = talk_of(held, name).err().unwrap();
                    assert_eq!(no.no, Some(No::Unknown), "{name}");
                }
            }
            assert!(
                began.elapsed() < Duration::from_secs(1),
                "it was waited for"
            );
            // What comes of another name is dropped as 0.50 drops it.
            runtime().unwrap().block_on(async {
                let (mut tx, mut rx) = held.connection.open_bi().await.unwrap();
                tx.write_all(b"\x05visit{\"app\":\"photos\"}\n")
                    .await
                    .unwrap();
                let mut one = [0];
                let end = tokio::time::timeout(Duration::from_secs(2), rx.read(&mut one));
                let end = end.await.expect("somebody has it");
                assert!(!matches!(end, Ok(Some(_))));
            });
            assert!(talks.recv_timeout(Duration::from_millis(300)).is_err());
            assert!(!held.ended());
        }
    }
}
