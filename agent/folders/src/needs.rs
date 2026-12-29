//! The jobs one app may do for another, and what each asks and gives
//! (contract, section 3). A name that is not here is a job two apps agree on.

pub struct Offer {
    pub name: &'static str,
    /// In a sentence: "Notes needs a database".
    pub a: &'static str,
    /// The words one may add to `needs.<offer>`, beside `optional`.
    pub words: &'static [&'static str],
    /// What it gives, as `@need.<offer>.<field>@`.
    pub gives: &'static [&'static str],
}

const ANSWERS: &[&str] = &["run", "port", "path"];
const ANY: &[&str] = &["url", "host", "port", "password"];

pub const OFFERS: &[Offer] = &[
    Offer {
        name: "database",
        a: "a database",
        words: &["also", "extensions"],
        gives: &["url", "host", "port", "name", "user", "password"],
    },
    Offer {
        name: "files",
        a: "a store for files",
        words: &[],
        gives: &["url", "bucket", "key", "password"],
    },
    Offer {
        name: "mail",
        a: "a mail sender",
        words: &[],
        gives: &["host", "port", "user", "password"],
    },
    Offer {
        name: "models",
        a: "an AI model",
        words: &[],
        gives: &["url", "password"],
    },
    Offer {
        name: "sign-in",
        a: "a sign-in",
        words: &["callbacks", "logout", "launch"],
        gives: &["url", "client", "password"],
    },
    Offer {
        name: "assistants",
        a: "an assistant",
        words: &["run", "port", "path", "about"],
        gives: &["password"],
    },
    Offer {
        name: "metrics",
        a: "a collector of numbers",
        words: ANSWERS,
        gives: &[],
    },
    Offer {
        name: "dashboards",
        a: "a place for dashboards",
        words: &["show"],
        gives: &[],
    },
    Offer {
        name: "exit",
        a: "a VPN",
        words: &["runs"],
        gives: &[],
    },
    Offer {
        name: "graphics",
        a: "a graphics chip",
        words: &["runs"],
        gives: &[],
    },
];

/// The jobs nothing does yet, whatever the home has.
pub const LATER: [&str; 5] = ["files", "assistants", "dashboards", "exit", "graphics"];

pub fn known(name: &str) -> Option<&'static Offer> {
    OFFERS.iter().find(|o| o.name == name)
}

pub fn gives(name: &str) -> &'static [&'static str] {
    known(name).map_or(ANY, |o| o.gives)
}
