//! `cloudflared` on an OS that runs no apps for a home: every call refuses
//! (node/way_in/).

use std::path::{Path, PathBuf};

use crate::os::way_in::Files;

pub const SUPPORTED: bool = false;
pub const WALLED: bool = false;

const WHY: &str = "a computer with this system runs no apps, so no address leads to it";

pub fn look_at_wall() -> anyhow::Result<()> {
    anyhow::bail!("there is no wall here to look at")
}

pub fn can() -> Result<(), String> {
    Err(WHY.into())
}

pub fn program(files: &Files) -> PathBuf {
    files.dir.join("way-in.exe")
}

pub fn mark(_: &Path) -> Option<String> {
    None
}

pub fn networks() -> Vec<String> {
    vec![]
}

pub fn start(_: &Files, _: &[String]) -> Result<(), String> {
    Err(WHY.into())
}

pub fn runs() -> bool {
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
