//! What `cloudflared` says, line by line, and what that means. Its log is read
//! and not its page of numbers: that page is a port, and the wall closes ports.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::os::way_in::{Wall, ASKED_CLOSED, NO_WALL, TUNNEL_CLOSED};

/// Why it does not answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// No name was found: there is no internet, or the name servers are closed.
    Offline,
    /// There is internet, and port 7844 leads nowhere.
    Blocked,
    /// This computer itself lets nothing out to where the tunnels are now.
    Closed,
    /// It has to ask api.cftunnel.com first, and this network blocks that.
    AskingBlocked,
    /// The same, and our own wall closes it.
    AsksMore,
    /// Cloudflare does not take the key: the tunnel is gone, or another's.
    Refused,
    /// Cloudflare did not let it in this time.
    NotNow,
    NoWall,
}

/// One run of it, as its lines tell it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// Its lines to Cloudflare that stand, by number. One is enough.
    lines: BTreeSet<u64>,
    names_failed: bool,
    /// Our wall does not let it ask api.cftunnel.com.
    asked_closed: bool,
    /// The account sent it other rules: they win over ours.
    pub other_rules: bool,
    /// How many visits did not reach the front.
    pub front_failed: u64,
    pub trouble: Option<Trouble>,
}

impl Heard {
    /// By port alone a wall lets nothing out on 443.
    pub fn behind(wall: Wall) -> Self {
        Self {
            asked_closed: wall != Wall::Whole,
            ..Self::default()
        }
    }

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
            // Only this word is about the key: a tunnel that is gone, or another
            // secret. The rest may pass (too many at once, its own trouble).
            "Register tunnel error from server side" => {
                self.trouble = Some(match error.contains("Unauthorized") {
                    true => Trouble::Refused,
                    false => Trouble::NotNow,
                });
            }
            // Cloudflare can switch this on by a record in its DNS, for a version that
            // did without. It asks for ever, and tries no tunnel before the answer.
            "Bootstrap request failed; retrying" if !self.answers() => {
                let offline = error.contains("lookup ") || error.contains("network is unreachable");
                self.trouble = Some(match () {
                    () if offline => Trouble::Offline,
                    // It was asked, and its answer was no good.
                    () if !error.starts_with("fetch ") => Trouble::NotNow,
                    () if self.asked_closed => Trouble::AsksMore,
                    () => Trouble::AskingBlocked,
                });
            }
            "Updated to new configuration" => self.other_rules = true,
            NO_WALL => self.trouble = Some(Trouble::NoWall),
            TUNNEL_CLOSED => self.trouble = Some(Trouble::Closed),
            ASKED_CLOSED => self.asked_closed = true,
            // Of one visit, with no message. A target of other rules ends so too.
            _ if error.starts_with("Unable to reach the origin service") => self.front_failed += 1,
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
