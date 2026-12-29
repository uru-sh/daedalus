//! What a phone keeps of its line. The app has the disk and the library none: it hands
//! the text in when it starts, and reads it back when it changed.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::Store;
use crate::util::LockExt;

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    /// The last note's.
    number: u64,
    /// `super::Kept`: a key and passes, so nobody prints it.
    line: serde_json::Value,
}

#[derive(Default)]
pub struct Memory(Mutex<Kept>);

impl Memory {
    /// From what `text` said before. Of one that cannot be read nothing is
    /// left: the home says it again.
    pub fn new(text: &str) -> Self {
        Self(Mutex::new(serde_json::from_str(text).unwrap_or_default()))
    }
    pub fn text(&self) -> String {
        serde_json::to_string(&*self.0.lock_ok()).unwrap_or_default()
    }
}

impl Store for Memory {
    fn load(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(&self.0.lock_ok().line).ok()
    }
    fn keep(&self, text: &[u8]) -> Result<()> {
        self.0.lock_ok().line = serde_json::from_slice(text)?;
        Ok(())
    }
    /// The app may be ended before it kept this one: the clock is past it then.
    fn number(&self) -> Result<u64> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let mut kept = self.0.lock_ok();
        kept.number = now.max(kept.number + 1);
        Ok(kept.number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::home as line;

    #[test]
    fn what_the_app_kept_is_what_the_line_finds() {
        let first = Memory::new("");
        let kept = line::Kept::load(&first);
        kept.keep(&first).unwrap();
        let (a, b) = (first.number().unwrap(), first.number().unwrap());
        assert!(a > 1_700_000_000 && b > a);
        let next = Memory::new(&first.text());
        assert!(line::Kept::load(&next).address_key == kept.address_key);
        assert!(next.number().unwrap() > b);
        // Another app's, or half of one.
        for bad in ["", "{", "[1]", &first.text()[..20]] {
            assert!(line::Kept::load(&Memory::new(bad)).address_key != kept.address_key);
        }
    }
}
