//! What `cloudflared` says, line by line, and what that means. Its log is read
//! and not its page of numbers: that page is a port, and the wall closes ports.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::os::way_in::NO_WALL;

/// Why it does not answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// No name was found: there is no internet, or none yet.
    Offline,
    /// There is internet, and port 7844 leads nowhere.
    Blocked,
    /// Cloudflare does not take the key: the tunnel is gone, or another's.
    Refused,
    NoWall,
}

/// One run of it, as its lines tell it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// Its lines to Cloudflare that stand, by number. One is enough.
    lines: BTreeSet<u64>,
    names_failed: bool,
    pub trouble: Option<Trouble>,
}

impl Heard {
    pub fn answers(&self) -> bool {
        !self.lines.is_empty()
    }

    pub fn line(&mut self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let word = |k: &str| v[k].as_str().unwrap_or_default();
        let (said, error) = (word("message"), word("error"));
        let number = v["connIndex"].as_u64();
        match said {
            "Registered tunnel connection" => {
                self.lines.extend(number);
                self.trouble = None;
            }
            "precheck" if word("component") == "DNS Resolution" => {
                self.names_failed |= word("status") == "fail";
            }
            "precheck complete" => {
                if v["hard_fail"] == true && !self.answers() {
                    self.trouble = Some(match self.names_failed {
                        true => Trouble::Offline,
                        false => Trouble::Blocked,
                    });
                }
                self.names_failed = false;
            }
            "Register tunnel error from server side" => self.trouble = Some(Trouble::Refused),
            NO_WALL => self.trouble = Some(Trouble::NoWall),
            _ if said.starts_with("edge discovery: error looking up") => {
                self.trouble = Some(Trouble::Offline);
            }
            // The first it asks of all, over the ordinary port: with no name
            // found there, nothing after it is about port 7844.
            _ if !self.answers()
                && (error.contains("no such host") || error.contains("network is unreachable")) =>
            {
                self.trouble = Some(Trouble::Offline);
            }
            _ => {}
        }
        // Each of these is of a line that no longer stands.
        let down = [
            "Unregistered tunnel connection",
            "Lost connection with the edge",
            "Connection terminated",
            "Serve tunnel error",
            "Unable to establish connection.",
        ];
        if down.contains(&said) || said.starts_with("Retrying connection in up to") {
            if let Some(n) = number {
                self.lines.remove(&n);
            }
        }
    }
}
