//! `cloudflared` on an OS that runs no apps for a home: every call refuses
//! (node/way_in/).

use std::path::{Path, PathBuf};

use crate::os::way_in::{Files, Wall};

pub const SUPPORTED: bool = false;
pub const TRIED: bool = false;
pub const WALL: Wall = Wall::None;

const WHY: &str = "a computer with this system runs no apps, so no address leads to it";

pub fn look_at_wall(_: &[String]) -> anyhow::Result<()> {
    anyhow::bail!("there is no wall here to look at")
}

pub fn can() -> Result<(), String> {
    Err(WHY.into())
}

pub fn computer() -> Result<String, String> {
    Err(WHY.into())
}

pub fn not_in_backups(_: &Path) -> Result<(), String> {
    Ok(())
}

pub fn program(files: &Files) -> PathBuf {
    files.dir.join("way-in.exe")
}

pub fn mark(_: &Path) -> Option<String> {
    None
}

pub fn start(_: &Files) -> Result<(), String> {
    Err(WHY.into())
}

pub fn runs() -> bool {
    false
}

pub fn too_much() -> bool {
    false
}

pub fn stop() -> Result<(), String> {
    Ok(())
}

pub fn there() -> bool {
    false
}

pub fn leave() -> Result<(), String> {
    Ok(())
}
