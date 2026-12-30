//! Says a list to a computer of 0.50 or 0.51, in its words (list/before.rs).
//!
//! **Goes** with them (core/src/link/before.rs, `GOES_IN`).

use super::*;
use crate::list::before::{Order, Said, Stand, SAID};

impl Places {
    /// The same to a Daedalus that knows no list (list/before.rs): each line
    /// that changed, the oldest first.
    pub(super) fn say_before(
        &self,
        registry: &Registry,
        home: &Identity,
        held: &Held,
        next: &Next,
        mut lines: Vec<Line>,
    ) -> Result<()> {
        lines.retain(|l| {
            let row = daedalus_plan::rows::app_of(&l.thing).and_then(|app| next.rows.get(app));
            row.is_none_or(|r| !r.settled())
        });
        lines.sort_by_key(|l| l.since);
        for its in lines {
            let app = daedalus_plan::rows::app_of(&its.thing).unwrap_or_default();
            let row = next.rows.get(app);
            // A computer that just came back has not said its version yet.
            let theirs = version(registry, &next.on);
            let theirs = match &its.wants {
                Wants::Plan(_) => theirs.context("its version is not known yet")?,
                _ => theirs.unwrap_or_default(),
            };
            let by = Bytes32(*home.public_key().as_bytes());
            let order = match Order::of(&its, by, &theirs, &next.values()) {
                Ok(order) => order,
                Err(why) => {
                    if let Some(row) = row {
                        self.ends(next, app, row, Word::Failed.says(why));
                    }
                    continue;
                }
            };
            let talk = held.open(talk::RUN, OPEN);
            let mut sock = Sock::Line(talk.context("it takes no orders")?);
            self.sent(next, Some(app))?;
            speak(&mut sock, order.sign(home, &next.on.key.0)?)?;
            loop {
                let said: Said = serde_json::from_str(&line(&mut sock, SAID, QUIET)?)?;
                ensure!(said.number == its.since, "an answer to another order");
                step();
                let stand = said.stand;
                self.heard(
                    &next.on,
                    next.number,
                    vec![said.seen(&its, row.is_some_and(Row::runs))],
                );
                match stand {
                    Stand::Doing => {}
                    Stand::Later => bail!("not now"),
                    _ => break,
                }
            }
        }
        // Nothing changed for it: an older one is not told what stays.
        self.heard(&next.on, next.number, vec![]);
        Ok(())
    }
}
