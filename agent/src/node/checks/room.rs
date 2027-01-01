//! How much room a disk still has for what people bring to their apps, said
//! before it is full.
//!
//! - **Low**: less than a tenth of the disk is left, or 20 GB where a tenth is
//!   more. A tenth of a big disk is months of photos, and a word that is there
//!   for months is not read. A phone's first copy is 10 to 20 GB in one evening,
//!   so 20 GB is the least that leaves a day to act. On a small disk a tenth
//!   would come after `Last`: there it is 4 GB, twice that.
//! - **Last**: less than 2 GB is left. One long film fills that, and an app with a
//!   database has to be able to write, or it stops whole.
//! - Full is another thing (`full`, 100 MB): then programs stop.
//!
//! Daedalus cannot stop what people bring, so it says it and stops nothing.

use serde::{Deserialize, Serialize};

use super::{size, GB};

const LOW: u64 = 20 * GB;
const LEAST: u64 = 4 * GB;
const LAST: u64 = 2 * GB;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Room {
    /// Nearly full: say so, in one line.
    Low,
    /// A problem, in red.
    Last,
    /// Also what a newer version says that this one does not know.
    #[default]
    #[serde(other)]
    Enough,
}

impl Room {
    /// Of a disk of `of` bytes with `left` for apps.
    pub fn of(left: u64, of: u64) -> Self {
        match left {
            _ if left < LAST => Self::Last,
            _ if left < (of / 10).clamp(LEAST, LOW) => Self::Low,
            _ => Self::Enough,
        }
    }

    /// The one line, begun with who has it ("Photos has"); None while there is
    /// enough.
    pub fn said(self, who: &str, left: u64) -> Option<String> {
        let left = size(left, false);
        (self != Self::Enough).then(|| format!("{who} {left} left on this disk."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearly_full_is_said_before_it_is_full() {
        let of = |left: u64, disk: u64| Room::of(left * GB, disk * GB);
        for (disk, enough, low) in [
            // A small disk of a small computer, and a phone's evening on a big one.
            (16, 4, 3),
            (32, 4, 3),
            (64, 7, 6),
            (128, 13, 12),
            (256, 20, 19),
            (1000, 20, 19),
            (8000, 20, 19),
        ] {
            assert_eq!(of(enough, disk), Room::Enough, "{enough} of {disk}");
            assert_eq!(of(low, disk), Room::Low, "{low} of {disk}");
            // Said in time on each: always well before the red one.
            assert_eq!(of(2, disk), Room::Low, "2 of {disk}");
            assert_eq!(of(1, disk), Room::Last, "1 of {disk}");
        }
        assert_eq!(Room::of(LAST - 1, 1000 * GB), Room::Last);
        assert_eq!(Room::of(0, 0), Room::Last);
    }

    #[test]
    fn it_is_one_line_and_nothing_while_there_is_enough() {
        let said = Room::Low.said("Photos has", 14 * GB + GB / 2);
        assert_eq!(said.unwrap(), "Photos has 14 GB left on this disk.");
        assert_eq!(Room::Enough.said("Photos has", 90 * GB), None);
        // A word of a newer one breaks no report.
        let read: Room = serde_json::from_str("\"tight\"").unwrap();
        assert_eq!(read, Room::Enough);
    }
}
