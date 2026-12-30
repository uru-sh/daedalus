//! How a computer hears its list, and tells how it stands: on the line, from
//! its own home, and in the words of a home that knows no list.

use std::io::Write;
use std::time::Instant;

use super::*;
use daedalus_core::net::line::Asked;

use crate::line::talk;
use crate::list::before::{Order, Said, ORDER};
use crate::list::LIST;
use crate::net::Sock;
use crate::node::front::{line, one_line};

/// How often a home that waits hears that it is still being done.
const ALIVE: Duration = Duration::from_secs(5);
/// How long the home has to say its list.
const SAY: Duration = Duration::from_secs(60);

impl Lines {
    /// The home opened a talk about what is to run here.
    pub fn asked(&self, asked: Asked, holder: Option<[u8; 32]>) {
        match asked.about.talk.as_str() {
            talk::RUN => self.talk_before(asked, holder),
            _ => self.talk(asked, holder),
        }
    }

    /// Its list, and how it stands until it is done.
    fn talk(&self, asked: Asked, holder: Option<[u8; 32]>) {
        let Ok(talk) = asked.yes() else {
            return;
        };
        let mut sock = Sock::Line(talk);
        let _ = sock.set_write_timeout(Some(SAY));
        let Ok(text) = line(&mut sock, LIST, SAY) else {
            return;
        };
        self.hear(&text, holder, &mut |answer| {
            sock.write_all(&one_line(answer)).is_ok()
        });
    }

    /// The same from a home that knows no list: one order, in its own words
    /// (list/before.rs).
    fn talk_before(&self, asked: Asked, holder: Option<[u8; 32]>) {
        let Ok(talk) = asked.yes() else {
            return;
        };
        let mut sock = Sock::Line(talk);
        let _ = sock.set_write_timeout(Some(SAY));
        let Ok(text) = line(&mut sock, ORDER, SAY) else {
            return;
        };
        let mut order = match Order::open(&text, &self.me) {
            Ok(order) => order,
            Err(e) => {
                tracing::warn!(error = format!("{e:#}"), "list: not an order");
                return;
            }
        };
        let heard = Heard {
            number: order.number,
            heard: 0,
            whole: false,
            lines: order.lines(),
            values: std::mem::take(&mut order.values),
        };
        let take = || Some(self.hear_from(order.by.0, heard.clone(), holder));
        self.follow(&take, &mut |answer| {
            let said = Said::of(&heard.lines, answer);
            sock.write_all(&one_line(&said)).is_ok()
        });
    }

    /// Takes a list and says how it stands, until nothing is left to do or
    /// nobody listens (`tell`).
    pub fn hear(
        &self,
        text: &str,
        holder: Option<[u8; 32]>,
        tell: &mut dyn FnMut(&Answer) -> bool,
    ) {
        self.follow(&|| self.take(text, holder), tell);
    }

    fn follow(&self, take: &dyn Fn() -> Option<Answer>, tell: &mut dyn FnMut(&Answer) -> bool) {
        let mut busy = true;
        let mut last: Option<(Answer, Instant)> = None;
        loop {
            // A busy computer takes it as soon as it can.
            let answer = match &last {
                Some((last, _)) if !busy => self.answer(last.number),
                _ => take(),
            };
            let Some(answer) = answer else { return };
            busy = answer.why.as_ref().is_some_and(|w| w.word == Word::Busy);
            let new = last
                .as_ref()
                .is_none_or(|(said, at)| *said != answer || at.elapsed() >= ALIVE);
            if new {
                step();
                if !tell(&answer) || !answer.goes_on() {
                    return;
                }
                last = Some((answer, Instant::now()));
            }
            std::thread::sleep(LOOK);
        }
    }

    /// How the list with this number stands; None once there is another.
    fn answer(&self, number: u64) -> Option<Answer> {
        let now = self.now.lock_ok();
        let kept = now.as_ref().ok().filter(|k| k.number == number)?;
        let (why, seen) = (None, self.seen(kept));
        Some(Answer { number, why, seen })
    }
}
