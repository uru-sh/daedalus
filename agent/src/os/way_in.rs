//! `cloudflared` as a job of the system: what node/way_in/ asks for, by the
//! same names on every OS, refusing where the agent runs no apps (`SUPPORTED`).
//! Here is what each of them says to the program: its files and its words.

use std::path::{Path, PathBuf};

/// Numbers for its account on a Mac.
pub mod ids;

pub use super::imp::way_in::{
    can, leave, look_at_wall, mark, networks, program, runs, start, stop, there, SUPPORTED, WALLED,
};

/// What the look at the wall writes into the program's log.
pub const NO_WALL: &str = "the wall around the tunnel is not up";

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
