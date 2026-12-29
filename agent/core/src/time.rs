//! The clock on the wall, which a person can set. This crate asks it here
//! alone.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn wall() -> SystemTime {
    SystemTime::now()
}

/// Since 1970.
pub fn unix() -> Duration {
    wall().duration_since(UNIX_EPOCH).unwrap_or_default()
}
