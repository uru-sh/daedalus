//! What a home says to a computer about the addresses its apps have on the
//! internet, and what it hears back: one line each, in a talk of its own
//! (`line::talk::ADDRESS`). Its first computer hears the same without a line.
//!
//! **Nothing here has a `Debug`**: the key of a tunnel goes one way, the key of
//! an app's address the other, and neither is ever in a log.

use serde::{Deserialize, Serialize};

use crate::node::way_in::Report;

/// The longest line of either side.
pub const LONGEST: usize = 64 << 10;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Ask {
    /// How all of it stands.
    Look,
    /// Open to whoever brings its key. The plan has to have said so before.
    Open {
        app: String,
    },
    /// Nobody comes in from the internet, and whoever is in goes.
    Close {
        app: String,
    },
    Key {
        app: String,
    },
    NewKey {
        app: String,
    },
    /// To be reached by this tunnel from now on.
    Keep {
        tunnel: String,
        key: String,
    },
    /// No address leads here any more. Answered once the tunnel has stopped.
    Gone,
    /// The home's word at each connection.
    Agree {
        leads: Leads,
    },
    /// An address of this computer was opened from outside, and answered or not.
    Opened {
        well: bool,
    },
}

/// By which tunnel addresses lead to a computer. That none does is a word of its
/// own: a field that is missing must never read as that, because it deletes a
/// key that only a new sign-in at Cloudflare brings back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Leads {
    None,
    By(String),
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    /// Why it was not done, in a person's words.
    pub no: Option<String>,
    /// Answers `Open`, `Key` and `NewKey`.
    pub key: Option<String>,
    /// Answers `Agree`: a tunnel leads here whose key is not here.
    pub needs_key: bool,
    /// The rest answers every question.
    pub apps: Vec<Here>,
    pub way: Option<Report>,
    /// Why no app here can have an address.
    pub cannot: Option<String>,
    /// Part of the home stays open to whoever holds the Cloudflare account.
    pub by_port: bool,
}

/// An app of this computer, as its front has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Here {
    pub app: String,
    /// The name that the plan opens to a key.
    pub name: Option<String>,
    pub open: bool,
    /// When somebody with the key was let in last, in seconds.
    pub last: Option<u64>,
    /// Where it opens on the home network, while it does.
    pub at_home: Option<String>,
}
