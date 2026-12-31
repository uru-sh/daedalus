//! `cloudflared` as a job of the system: what node/way_in/ asks for, by the
//! same names on every OS, refusing where the agent runs no apps (`SUPPORTED`).
//! Here is what each of them says to the program: its files and its words.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Numbers for its account on a Mac, and which computer this is.
pub mod ids;
pub mod needed;
/// The wall of a Mac.
pub mod ports;
pub mod wall;

pub use super::imp::way_in::{
    can, computer, leave, look_at_wall, mark, not_in_backups, program, runs, start, stop, there,
    too_much, SUPPORTED, TRIED, WALL,
};

/// How much of a home the system closes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wall {
    /// It reaches Cloudflare, with sites behind it, and nothing else.
    Whole,
    /// By port (ports.rs): what listens at home on 7844 or 53 stays open.
    Ports,
    None,
}

/// What the looks before a start write into the program's log.
pub const NO_WALL: &str = "the wall around the tunnel is not up";
pub const TUNNEL_CLOSED: &str =
    "this computer lets nothing out to where Cloudflare takes tunnels in";
pub const ASKED_CLOSED: &str = "this computer lets nothing out to api.cftunnel.com";

/// One of those, as a line of the log.
pub fn line(said: &str) -> String {
    let line = serde_json::json!({ "level": "error", "message": said });
    format!("{line}\n")
}

/// Its files.
#[derive(Clone, Debug)]
pub struct Files {
    pub dir: PathBuf,
    /// The front's socket (node/front/).
    pub door: PathBuf,
}

impl Files {
    pub fn here() -> Self {
        Self::of(&crate::core::paths::data_dir())
    }

    pub fn of(data: &Path) -> Self {
        Self {
            dir: data.join("way-in"),
            door: data.join("run").join("tunnel.sock"),
        }
    }

    pub fn key(&self) -> PathBuf {
        self.dir.join("key")
    }
    pub fn settings(&self) -> PathBuf {
        self.dir.join("settings.json")
    }
    pub fn log(&self) -> PathBuf {
        self.dir.join("log")
    }
}

/// The settings, whose one rule leads to `door`. JSON is YAML too, and no path
/// breaks it.
pub fn settings(door: &Path) -> String {
    serde_json::json!({
        "no-autoupdate": true,
        "ingress": [{ "service": format!("unix:{}", door.display()) }],
    })
    .to_string()
}

/// What it is started with, after its own name. The key is a file's name here.
pub fn arguments(settings: &Path, key: &Path) -> Vec<String> {
    let path = |p: &Path| p.display().to_string();
    [
        "tunnel",
        "--no-autoupdate",
        "--config",
        &path(settings),
        // Its page of numbers cannot be turned off: a port nobody knows, on
        // this computer alone.
        "--metrics",
        "127.0.0.1:0",
        "--management-diagnostics=false",
        "--output",
        "json",
        "--loglevel",
        "info",
        "--grace-period",
        "5s",
        "run",
        "--token-file",
        &path(key),
    ]
    .map(String::from)
    .to_vec()
}
