//! What League's `app.json` cannot say. The build finds it by its files
//! (agent/found.rs), so nothing outside this folder names it.
//!
//! - `code.json`: what a build has to know of it. `wire.rs`: the body of its
//!   messages.
//! - `reader/`: what a computer runs, on the client's and the game's own APIs.
//! - `home/`: what the home keeps, reads and answers.
//! - `actions.rs`, `datasets.rs`: its actions and the public item list it
//!   reads, compiled into controller-core and the edge.
//! - `page/`: its page. What it draws, no board of a `page.json` can.

#[cfg(feature = "controller")]
pub mod home;
pub mod reader;
pub mod wire;

use crate::integrations::{Integration, Manifest};

pub static INTEGRATION: Integration = Integration {
    id: "league",
    manifest: Manifest::Folder {
        app: include_str!("../app.json"),
        code: include_str!("code.json"),
    },
    reader: reader::READER,
    #[cfg(feature = "controller")]
    controller: home::PART,
};
