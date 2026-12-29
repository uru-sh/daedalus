//! The duties of a home: what it needs once, each done by one computer. A
//! computer says which ones it has (config.toml's `duties`). A home of one computer has
//! both there.
//!
//! What an app or a computer can do for others is an offer, and there may be
//! many of one (folders/src/offers.rs). A job is work that ends.

use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Duty {
    /// The settings, their history, the list of computers and the pages.
    Settings,
    /// People and how they sign in.
    SignIn,
    /// A newer computer's word.
    #[serde(other)]
    Unknown,
}

impl Duty {
    pub const ALL: [Duty; 2] = [Duty::Settings, Duty::SignIn];

    /// Its word in config.toml.
    pub fn name(self) -> &'static str {
        match self {
            Duty::Settings => "settings",
            Duty::SignIn => "sign-in",
            Duty::Unknown => "unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duty_reads_as_a_word_and_a_newer_one_stops_nothing() {
        assert_eq!(
            serde_json::to_string(&Duty::ALL).unwrap(),
            r#"["settings","sign-in"]"#
        );
        for duty in Duty::ALL {
            assert_eq!(serde_json::to_value(duty).unwrap(), duty.name());
        }
        let read: Vec<Duty> = serde_json::from_str(r#"["sign-in","weather"]"#).unwrap();
        assert_eq!(read, [Duty::SignIn, Duty::Unknown]);
    }
}
