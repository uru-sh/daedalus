//! Hears a home of 0.50 or 0.51, in its words (list/before.rs).
//!
//! **Goes** with them (core/src/link/before.rs, `GOES_IN`).

use super::*;
use crate::list::before::{Order, Said, ORDER};

impl Lines {
    /// The same from a home that knows no list: one order, in its own words
    /// (list/before.rs).
    pub(super) fn talk_before(&self, asked: Asked, holder: Option<[u8; 32]>) {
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
            heard: None,
            lines: order.lines(),
            values: std::mem::take(&mut order.values),
        };
        let take = || Some(self.hear_from(order.by.0, heard.clone(), holder));
        self.follow(&take, &mut |answer| {
            let said = Said::of(&heard.lines, answer);
            sock.write_all(&one_line(&said)).is_ok()
        });
    }
}
