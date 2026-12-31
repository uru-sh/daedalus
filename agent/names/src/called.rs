//! Which of its two names this program goes by (phase 16): the same build does
//! the work of either. It knows by the name of its own file, so a program put
//! in the new place is the new one, and nothing has to tell it.
//!
//! **Goes** in the release after the move, with node/moving/: one name is left.

use std::path::Path;
use std::sync::OnceLock;

use crate as names;

/// This release is the bridge: a computer that has it under the old name moves
/// (node/moving/). Until then nothing here goes by the new one, whatever
/// somebody calls the file.
pub const ON: bool = false;

/// One side's names, wherever a computer has them.
#[derive(Debug, PartialEq, Eq)]
pub struct Called {
    /// The program, the command, and the service on Linux and Windows.
    pub service: &'static str,
    /// The window's program.
    pub window: &'static str,
    /// The app, as people read it.
    pub app: &'static str,
    /// The folder of the program and of the data: a Mac's and Windows'. On Linux
    /// it is `service`.
    pub folder: &'static str,
    /// The service, for launchd and for Apple's signature.
    pub mac_service: &'static str,
    /// The app and its window's job, the same way.
    pub mac_app: &'static str,
}

pub static OLD: Called = Called {
    service: names::SERVICE,
    window: names::TRAY,
    app: names::APP,
    folder: names::SERVICE,
    mac_service: names::MAC_SERVICE,
    mac_app: names::MAC_APP,
};

pub static NEW: Called = Called {
    service: names::NEW_SERVICE,
    window: names::NEW_WINDOW,
    app: names::NEW_APP,
    folder: names::NEW_FOLDER,
    mac_service: names::NEW_MAC_SERVICE,
    mac_app: names::NEW_MAC_APP,
};

/// Both, for what looks for either.
pub static BOTH: [&Called; 2] = [&OLD, &NEW];

impl Called {
    pub fn is_new(&self) -> bool {
        *self == NEW
    }

    /// The other side's.
    pub fn other(&self) -> &'static Called {
        BOTH[usize::from(!self.is_new())]
    }

    /// The name of a program of this system's.
    pub fn file(name: &str) -> String {
        format!("{name}{}", std::env::consts::EXE_SUFFIX)
    }
}

/// By the name of a program or an app: `uru`, `uru.new` while it is asked its
/// version, `Uru.app.zip`.
pub fn by(file: &Path) -> &'static Called {
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let name = name.split('.').next().unwrap_or_default();
    if [NEW.service, NEW.window, NEW.app].contains(&name) {
        &NEW
    } else {
        &OLD
    }
}

/// This program's. Read once: an update moves its file.
pub fn mine() -> &'static Called {
    #[cfg(feature = "testing")]
    if let Some(c) = PRETENDED.get() {
        return c;
    }
    static MINE: OnceLock<&Called> = OnceLock::new();
    // The old command stays, as a link to the new program, and a Mac names the link.
    let file = || std::env::current_exe().and_then(|exe| exe.canonicalize());
    MINE.get_or_init(|| file().map_or(&OLD, |exe| by(&exe)))
}

#[cfg(feature = "testing")]
thread_local! {
    static PRETENDED: std::cell::Cell<Option<&'static Called>> = const { std::cell::Cell::new(None) };
}

/// A test's thread is this one from here on.
#[cfg(feature = "testing")]
pub fn pretend(c: &'static Called) {
    PRETENDED.set(Some(c));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_goes_by_the_name_of_its_file() {
        for exe in [
            "/opt/uru/bin/uru",
            "/opt/uru/bin/uru.new",
            "C/uru.exe",
            "/x/Uru.app/Contents/MacOS/uru-window",
            "Uru.app.zip",
        ] {
            assert_eq!(by(Path::new(exe)), &NEW, "{exe}");
        }
        for exe in [
            "/opt/daedalus-agent/bin/daedalus-agent",
            "/opt/uru/bin/daedalus-agent",
            "/x/uruguay",
            "/x/uru-other",
            "Daedalus Agent.app.zip",
            "",
        ] {
            assert_eq!(by(Path::new(exe)), &OLD, "{exe}");
        }
    }
}
