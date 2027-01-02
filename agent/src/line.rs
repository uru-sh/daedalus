//! The direct line (core/src/net/line.rs) between a computer and its home, as
//! the agent has it: what the two say about it is core/src/net/home.rs, the
//! home's side controller/line.rs.
//!
//! The link and santree's pipe go over the line when there is one, and the
//! way they always went when there is not. Updates never do: they come from
//! the release feed, and a line has no talk by which one could.

mod before;

use std::path::PathBuf;

use anyhow::{Context, Result};
pub use daedalus_core::net::home::{away, Ask, Before, Kept, Known, Mine, Store, Told};

pub use self::before::Talks;
use crate::meeting::number;
use crate::util::{write_atomic, Access};

/// A computer's file, and the home's (controller/line.rs).
pub const FILE: &str = "line.json";

/// What a talk over the line is for (`About::talk`). To any other the answer
/// is that it is not known here.
pub mod talk {
    /// The link (link/): each of its messages; to agents 0.50 and
    /// 0.51 all of it, as over TCP.
    pub use daedalus_core::link::talks::LINK;
    /// To the session host on the home, which checks the key itself.
    pub const SESSIONS: &str = "sessions";
    /// To the home: which apps of its other computers open here
    /// (node/front/away.rs).
    pub const APPS: &str = "apps";
    /// A visit to one of them: from a computer to the home, and from the home to
    /// the computer with the app.
    pub const VISIT: &str = "visit";
    /// A request to the models of the computer that is asked (node/models.rs),
    /// from the home.
    pub const MODEL: &str = "model";
    /// To the home: a request to its models, from an app the home put on this
    /// computer (node/asks.rs).
    pub const ASK: &str = "ask";
    /// From the home: what this computer is to have (crate::list).
    pub const LIST: &str = "list";
    /// From the home: the addresses that apps here have on the internet
    /// (crate::address).
    pub const ADDRESS: &str = "address";
    /// The same from a home of 0.50 or 0.51: one app (list/before.rs).
    pub const RUN: &str = "run";
}

/// What a side keeps of the line, private: the line's address key above all, so
/// that the address, and the passes for it, outlive a restart.
pub struct Files(pub PathBuf);
impl Store for Files {
    fn load(&self) -> Option<Vec<u8>> {
        std::fs::read(&self.0).ok()
    }
    fn keep(&self, text: &[u8]) -> Result<()> {
        write_atomic(&self.0, text, Access::Private).context("keeping the line's file")
    }
    fn number(&self) -> Result<u64> {
        // Beside it, one for all the notes of this computer.
        number::next(&self.0.with_file_name(number::FILE))
    }
}
