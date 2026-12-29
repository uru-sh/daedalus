//! What an app or a computer can do for others: an **offer**. This is the one
//! list of their names. An app's folder asks for one by its name (`needs`), a
//! computer's `config.toml` allows one by it (`allow`), and a computer tells its
//! home by it what it has (`Hello::offers`).
//!
//! A name an app writes that is not here is one that two apps agree on. What a
//! home needs once, the settings and the sign-in, is a duty (core/src/duties.rs).

pub struct Offer {
    pub name: &'static str,
    /// In a sentence: "Notes needs a database".
    pub a: &'static str,
    /// The words one may add to `needs.<offer>`, beside `optional`.
    pub words: &'static [&'static str],
    /// What it gives, as `@need.<offer>.<field>@`.
    pub gives: &'static [&'static str],
}

/// What a computer lets its home have, by the names in its own `allow`. The
/// games it reads are more of them, each by the id of its reader.
pub mod computer {
    /// How it is: processor, memory, disks.
    pub const STATE: &str = "state";
    /// What is set up on it.
    pub const INVENTORY: &str = "inventory";
    pub const APPS: &str = "apps";
    pub const AWAKE: &str = "awake";
    /// Which release of the agent it runs.
    pub const UPDATES: &str = "updates";
    pub const TOOLS: &str = "tools";
    pub const CLAUDE_SESSIONS: &str = "claude-sessions";
    pub const REMOTE_CONTROL: &str = "remote-control";
    pub const BUILDS: &str = "builds";
    /// The same word as an app's `needs.models`: a computer that runs models is
    /// who answers in the end.
    pub const MODELS: &str = super::MODELS;
    pub const SANTREE: &str = "santree";
    pub const SCREENSHOTS: &str = "screenshots";

    pub const ALL: [&str; 12] = [
        STATE,
        INVENTORY,
        APPS,
        AWAKE,
        UPDATES,
        TOOLS,
        CLAUDE_SESSIONS,
        REMOTE_CONTROL,
        BUILDS,
        MODELS,
        SANTREE,
        SCREENSHOTS,
    ];
}

pub const MODELS: &str = "models";
/// The way in to a computer's pages: every page needs it, so no folder asks.
pub const DOOR: &str = "door";

const ANSWERS: &[&str] = &["run", "port", "path"];
const ANY: &[&str] = &["url", "host", "port", "password"];

/// What one app may do for another (contract, section 3).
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
        name: MODELS,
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

/// The offers nobody makes yet, whatever the home has.
pub const LATER: [&str; 5] = ["files", "assistants", "dashboards", "exit", "graphics"];

pub fn known(name: &str) -> Option<&'static Offer> {
    OFFERS.iter().find(|o| o.name == name)
}

pub fn gives(name: &str) -> &'static [&'static str] {
    known(name).map_or(ANY, |o| o.gives)
}
