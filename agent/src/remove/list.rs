//! Everything Daedalus makes on a computer, and who takes it away: the one
//! list the removal works from, for each system. A place in the code that
//! makes something new and is not in `made.rs` fails a test there, which asks
//! for a line here.
//!
//! Three rules. A folder with our name is still asked what is in it: only
//! names we know go, and what a person put there stays. A folder others use
//! too goes only when install made it (`made.json`) and nothing is in it.
//! What the system holds for us (a service, an account) is taken away by
//! `os::svc::Leaving`, and is a line here all the same.
//!
//! The order is the order it is done in (remove/mod.rs).

use std::path::{Path, PathBuf};

use daedalus_names as names;

use crate::called::{self, both, Called, NEW, OLD};

/// Where things are on this computer. Under a folder of their own in a test.
#[derive(Clone, Debug, PartialEq)]
pub struct Where {
    /// `/`, or a test's folder: before every path of the system's.
    pub root: PathBuf,
    /// The folder config.toml is in, and the one it moved the rest to.
    pub config: PathBuf,
    pub data: PathBuf,
    /// Each person's home folder.
    pub homes: Vec<PathBuf>,
    /// This computer keeps the home's settings.
    pub home: bool,
    /// Shared folders that were not there before install, from `made.json`.
    pub made: Vec<PathBuf>,
}

impl Where {
    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path.trim_start_matches(['/', '\\']))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Is {
    /// One file, or a link that we made.
    File(PathBuf),
    /// A folder that is ours with all in it.
    Folder(PathBuf),
    /// In this folder, what has one of these names (`*` is anything), files
    /// alone; then the folder, once nothing is in it.
    Files(PathBuf, &'static [&'static str]),
    /// A link, if it leads into this folder of ours.
    Link(PathBuf, PathBuf),
    /// A folder others use too.
    Shared(PathBuf),
    /// The tools of the home's list, and the folder their starters are in.
    /// They go as one that left the list does: a copy that was handed over is
    /// back (daedalus-tools `place.rs`).
    Tools {
        root: PathBuf,
        bin: PathBuf,
        windows: bool,
    },
    /// The system's own, which `os::svc::Leaving` takes away.
    System,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// Names it in `made.rs`.
    pub id: &'static str,
    /// What it is, for a person. Those with the same words are one line.
    pub what: &'static str,
    pub is: Is,
    /// A person's data: it stays with "Keep my data".
    pub data: bool,
    /// Whose home it is in: no link below that is followed.
    pub home: Option<PathBuf>,
}

pub const PROGRAM: &str = "Daedalus itself";
pub const STARTS: &str = "What starts Daedalus by itself";
pub const SETTINGS: &str = "What Daedalus knows of this computer and your home";
pub const HOME: &str = "Your home: who belongs to it, and its settings";
pub const LOGS: &str = "Its logs";
pub const APPS: &str = "The programs your apps ran with";
pub const DATA: &str = "What your apps keep";
pub const WINDOW: &str = "What the Daedalus window kept";
pub const TOOLS: &str = "The tools Daedalus put here";
pub const TUNNEL: &str = "The way in from the internet";
pub const MODELS: &str = "What your models ran with";
pub const MODEL_FILES: &str = "Your models";
pub const PACKAGES: &str = "What was added from your system's own programs";
pub const RUNNERS: &str = "What builds for GitHub left here";
pub const SHARED: &str = "Folders that were made for it";

/// Beside the tools themselves.
const TOOL_FILES: &[&str] = &["lock", "picked.json", HALF];

/// What is written beside a file before it takes its place (util.rs).
const HALF: &str = ".*.tmp";

/// The first line: with it done nothing of ours starts anything again.
pub const JOBS: &str = "jobs";
/// The window closes: all but what it uses is gone by then.
pub const WINDOW_OPEN: &str = "window-open";

/// The word that a removal began (`remove::Marker`).
pub const MARKER: &str = "removing.json";
/// The shared folders install made.
pub const MADE: &str = "made.json";
/// Packages of the system come, or go (install.sh, os/linux/packages.rs).
pub const ADDING: &str = "adding-packages";
pub const TAKING: &str = "taking-packages.json";
/// Lemonade on a Linux, where Daedalus put it (os/linux/lemonade.rs).
pub const LEMONADE: &str = concat!("/opt/", names::service!(), "/lemonade");

/// `cloudflared` on a Linux (os/linux/way_in.rs): its program and its unit. They stay
/// so when the computer goes to the new name (node/moving/), as Lemonade does: its
/// account lives in that folder, and one unit is never two tunnels.
pub const TUNNEL_PROGRAM: &str = concat!("/opt/", names::service!(), "/way-in");
pub const TUNNEL_UNIT: &str = concat!(names::service!(), "-way-in.service");
/// Beside its folder: whoever changes that holds it (node/way_in/).
const TUNNEL_LOCK: &str = "way-in.lock";

/// The files in the data folder.
const DATA_FILES: &[&str] = &[
    "identity.key",
    "identity.next.key",
    "rotation.json",
    "policy.json",
    "state.json",
    "session.json",
    "installer.json",
    "tunnel.toml",
    "who.json",
    "who-heard.json",
    "line.json",
    "home-line.json",
    "line-talks.json",
    "home-apps.json",
    "front.json",
    "address-number",
    "agent.lock",
    "linux-pin.json",
    "tested-1.signed",
    "made.json.new",
    HALF,
];
const LOG_FILES: &[&str] = &[
    "agent.log*",
    "tray.log*",
    "launchd.log",
    "lemonade-install.log",
    "claude-rc.log*",
    "claude-session-*.log*",
    HALF,
];
/// A person's own part: the session's and the window's.
const USER_FILES: &[&str] = &[
    "session.log*",
    "claude-rc.log*",
    "claude-session-*.log*",
    "claude-recovery.json",
    "session*.lock",
    "tray.log*",
    "tray.err",
    "tray.lock",
    "status.json",
    "lemonade-install.log",
    "prefs.json",
    "device",
    "window.sock",
    HALF,
];

/// The new program's folder: how far going to the new name is (node/moving/), and
/// what launchd says of the new service.
const PROGRAM_FILES: &[&str] = &["move.json", "answer.json", "launchd.log", HALF];

struct List<'a> {
    w: &'a Where,
    all: Vec<Thing>,
    home: Option<PathBuf>,
    windows: bool,
}

impl List<'_> {
    fn put(&mut self, id: &'static str, what: &'static str, is: Is) -> &mut Thing {
        self.all.push(Thing {
            id,
            what,
            is,
            data: false,
            home: self.home.clone(),
        });
        self.all.last_mut().expect("just put there")
    }

    fn system(&mut self, id: &'static str, what: &'static str) -> &mut Thing {
        self.put(id, what, Is::System)
    }

    /// `old` became `new`, and is a link to it: that goes. False where it is not.
    fn moved(&mut self, id: &'static str, what: &'static str, old: PathBuf, new: PathBuf) -> bool {
        let is = both() && std::fs::read_link(&old).is_ok_and(|to| to == new);
        if is {
            self.put(id, what, Is::Link(old, new));
        }
        is
    }

    /// What a home folder has of it. `state` and `logs` below it, and the
    /// folders the window's own engine makes, all of its identifier's name.
    fn user(&mut self, state: Of, logs: Of, window: &[String]) {
        for home in self.w.homes.clone() {
            self.home = Some(home.clone());
            for c in called::here() {
                self.users(&home, c, state, logs);
            }
            for path in window {
                self.put("window", WINDOW, Is::Folder(home.join(path)));
            }
            self.home = None;
        }
    }

    fn users(&mut self, home: &Path, c: &Called, state: Of, logs: Of) {
        let at = |of: Of| (home.join(of(&OLD)), home.join(of(&NEW)));
        let was = |l: &mut Self, of| {
            let (old, new) = at(of);
            !c.is_new() && l.moved("user", WINDOW, old, new)
        };
        let (state_moved, logs_moved) = (was(self, state), was(self, logs));
        let (state, logs) = (home.join(state(c)), home.join(logs(c)));
        if !state_moved {
            for dir in ["gcroots", "jobs", "holder", "kept"] {
                self.put("user", WINDOW, Is::Folder(state.join(dir)));
            }
            let tools = state.join("tools");
            let bin = home.join(".local").join("bin");
            let is = Is::Tools {
                root: tools.clone(),
                bin,
                windows: self.windows,
            };
            self.put("tools", TOOLS, is);
            self.put("tools", TOOLS, Is::Files(tools, TOOL_FILES));
        }
        if !(logs_moved || state_moved && logs.starts_with(&state)) {
            self.put("user", WINDOW, Is::Files(logs.clone(), USER_FILES));
        }
        if !state_moved && logs != state {
            self.put("user", WINDOW, Is::Files(state, USER_FILES));
        }
    }

    /// The data folder, all but what is taken away last.
    fn data(&mut self) {
        let data = self.w.data.clone();
        let apps = data.join("containers");
        self.put("apps-switch", APPS, Is::File(apps.join("on")));
        self.put("apps-switch", APPS, Is::File(apps.join("remove")));
        // They go with the home that gave them.
        self.put("orders", SETTINGS, Is::File(apps.join("orders.json")));
        // The secrets, their notes, and where each folder is. What people brought
        // to another disk stays there (node/containers/disks.rs).
        self.put("apps-secrets", DATA, Is::Folder(apps.join("secrets")))
            .data = true;
        let record: &[&str] = &[
            "places.json",
            "libraries.json",
            "state.json",
            "copies.json",
            HALF,
        ];
        self.put("apps-record", DATA, Is::Files(apps, record)).data = true;

        // The home, where this computer started one (controller/home.rs). Its
        // pages came with the program; the rest is nowhere else.
        let home = data.join("home");
        self.put("home", PROGRAM, Is::Folder(home.join("pages")));
        self.put("home", HOME, Is::Folder(home)).data = true;

        let runners = data.join("runners");
        for dir in ["cache", "jobs"] {
            self.put("runners", RUNNERS, Is::Folder(runners.join(dir)));
        }
        let files: &[&str] = &["active.json", HALF];
        self.put("runners", RUNNERS, Is::Files(runners, files));
        let providers = data.join("providers");
        self.put(
            "providers",
            SETTINGS,
            Is::Folder(providers.join("lemonade")),
        );
        let files: &[&str] = &["lemonade-install.json", "lemonade-power.json", HALF];
        self.put("providers", SETTINGS, Is::Files(providers, files));
        self.put(
            "sockets",
            SETTINGS,
            Is::Files(data.join("run"), &["*.sock"]),
        );
        self.put("logs", LOGS, Is::Files(data.join("logs"), LOG_FILES));
        self.put("data", SETTINGS, Is::Files(data, DATA_FILES)).data = self.w.home;
    }

    /// Folders others use too that the program itself is in: the very last.
    fn programs_folders(&self) -> impl Fn(&Path) -> bool {
        let all = [self.w.at("/opt"), self.w.at("/usr/local")];
        move |dir| all.iter().any(|p| dir.starts_with(p))
    }

    fn shared(&mut self, which: impl Fn(&Path) -> bool) {
        for dir in self.w.made.clone() {
            if which(&dir) {
                self.home = self.w.homes.iter().find(|h| dir.starts_with(h)).cloned();
                self.put("shared", SHARED, Is::Shared(dir));
                self.home = None;
            }
        }
    }

    /// The last of it: with these gone nothing here knows that a removal
    /// began, and nothing but the program is left to remove.
    /// `was`: the folder's place under the old name.
    fn last_of_data(&mut self, was: PathBuf) {
        let (config, data) = (self.w.config.clone(), self.w.data.clone());
        self.moved("data", SETTINGS, was, config.clone());
        let program = self.programs_folders();
        self.shared(|dir| !program(dir));
        self.put("made", SETTINGS, Is::File(data.join(MADE)));
        self.put("config", SETTINGS, Is::File(config.join("config.toml")))
            .data = self.w.home;
        self.put("marker", SETTINGS, Is::File(data.join(ADDING)));
        self.put("marker", SETTINGS, Is::File(data.join(TAKING)));
        self.put("marker", SETTINGS, Is::File(config.join(MARKER)));
        let none: &[&str] = &[];
        if data != config {
            self.put("data", SETTINGS, Is::Files(data, none));
        }
        self.put("data", SETTINGS, Is::Files(config, none));
    }
}

/// Where one side has something.
type Of = fn(&Called) -> String;

/// What the updater has beside a program while it changes it.
macro_rules! programs {
    ($($name:expr),*) => {
        &[$($name, concat!($name, ".new"), concat!($name, ".old*"), concat!($name, ".bad*"),
            concat!($name, ".download")),*]
    };
}

pub fn linux(w: &Where) -> Vec<Thing> {
    let mut l = List {
        w,
        all: vec![],
        home: None,
        windows: false,
    };
    l.system(JOBS, STARTS);
    l.system("apps-running", APPS);
    let system = w.at("/etc/systemd/system");
    for c in called::here() {
        let unit = format!("{}.service", c.service);
        let session = format!("{}-session.service", c.service);
        let app = format!("{}.desktop", c.window);
        for path in [
            system.join("multi-user.target.wants").join(&unit),
            system.join(&unit),
            w.at("/etc/systemd/user").join(&session),
            w.at("/etc/xdg/autostart").join(&app),
            w.at("/usr/local/share/applications").join(&app),
        ] {
            l.put("units", STARTS, Is::File(path));
        }
        for home in &w.homes {
            l.home = Some(home.clone());
            let wants = home.join(".config/systemd/user/default.target.wants");
            l.put("units", STARTS, Is::File(wants.join(&session)));
            l.home = None;
        }
    }

    l.system("lingering", STARTS);
    l.system("units", STARTS);

    // With its key. Its folder in the data goes whether data is kept or not.
    l.system("way-in", TUNNEL);
    for dir in [w.at(TUNNEL_PROGRAM), w.data.join("way-in")] {
        l.put("way-in", TUNNEL, Is::Folder(dir));
    }
    let unit = w.at("/run/systemd/system").join(TUNNEL_UNIT);
    l.put("way-in", TUNNEL, Is::File(unit));
    l.put("way-in", TUNNEL, Is::File(w.data.join(TUNNEL_LOCK)));

    let apps = w.at("/var/lib/uru-apps");
    for dir in ["home", "files", "cache"] {
        l.put("apps-made-again", APPS, Is::Folder(apps.join(dir)));
    }
    l.put(
        "apps-made-again",
        APPS,
        Is::Folder(w.at("/run/daedalus-agent-containers")),
    );
    l.put("apps-data", DATA, Is::Folder(apps.join("apps"))).data = true;
    l.put("apps-data", DATA, Is::Files(apps, &[])).data = true;
    l.system("apps-account", DATA).data = true;

    // Only the one Daedalus put there: a package of the system's stays.
    l.system("lemonade", MODELS);
    for dir in ["", ".new", ".old"] {
        l.put(
            "lemonade",
            MODELS,
            Is::Folder(w.at(&format!("{LEMONADE}{dir}"))),
        );
    }
    // systemd's own way to keep the folder of an account it makes each time.
    let kept = Path::new("private/lemonade");
    let link = Is::Link(w.at("/var/lib/lemonade"), kept.into());
    l.put("lemonade-models", MODEL_FILES, link).data = true;
    l.put(
        "lemonade-models",
        MODEL_FILES,
        Is::Folder(w.at("/var/lib").join(kept)),
    )
    .data = true;
    l.system("packages", PACKAGES);

    l.data();
    l.system(WINDOW_OPEN, WINDOW);
    let state: Of = |c| format!(".local/state/{}", c.service);
    l.user(
        state,
        state,
        &[
            concat!(".local/share/", names::mac_app!()).into(),
            concat!(".cache/", names::mac_app!()).into(),
            concat!(".config/", names::mac_app!()).into(),
        ],
    );
    l.last_of_data(w.at("/var/lib").join(OLD.service));
    // The window's program first: with ours gone, nothing is left to ask again.
    let all = [
        (
            &NEW,
            programs!(names::new_window!()),
            programs!(names::new_service!()),
        ),
        (
            &OLD,
            programs!(names::tray!()),
            programs!(names::service!()),
        ),
    ];
    for (c, window, service) in all.into_iter().filter(|(c, ..)| called::here().contains(c)) {
        let folder = w.at("/opt").join(c.service);
        let command = w.at("/usr/local/bin").join(c.service);
        l.put("program", PROGRAM, Is::Link(command, folder.clone()));
        for names in [window, service] {
            l.put("program", PROGRAM, Is::Files(folder.join("bin"), names));
        }
        let files: &[&str] = if c.is_new() { PROGRAM_FILES } else { &[] };
        l.put("program", PROGRAM, Is::Files(folder, files));
    }
    // The old command stays after a move, and leads to the new program.
    if both() {
        let old = w.at("/usr/local/bin").join(OLD.service);
        let new = w.at("/opt").join(NEW.service);
        l.put("program", PROGRAM, Is::Link(old, new));
    }
    let program = l.programs_folders();
    l.shared(program);
    l.all
}

pub fn macos(w: &Where) -> Vec<Thing> {
    let mut l = List {
        w,
        all: vec![],
        home: None,
        windows: false,
    };
    l.system(JOBS, STARTS);
    l.system("apps-running", APPS);
    for c in called::here() {
        for (jobs, name) in [
            ("/Library/LaunchDaemons", c.mac_service),
            ("/Library/LaunchAgents", c.mac_app),
        ] {
            let path = w.at(jobs).join(format!("{name}.plist"));
            l.put("units", STARTS, Is::File(path));
        }
    }
    l.system("app-names", STARTS);

    // With its key: it goes whether data is kept or not.
    l.system("way-in", TUNNEL);
    let tunnel = w.data.join("way-in");
    l.put("way-in", TUNNEL, Is::Folder(tunnel));
    l.put("way-in", TUNNEL, Is::File(w.data.join(TUNNEL_LOCK)));

    // The small Linux: all of it but the disk, then the disk.
    let linux = w.data.join("linux");
    let own = linux.join("own");
    l.put("apps-made-again", APPS, Is::Folder(linux.join("images")));
    l.put("apps-data", DATA, Is::File(own.join("data.img")))
        .data = true;
    // The disks an older one left (os/brought.rs): what apps keep is on them.
    let left = own.join("left");
    l.put("apps-data", DATA, Is::Files(left, &["*.img"])).data = true;
    let files: &[&str] = &["*.sock", "*.img", "*.log*", "*.json", "mac", "lock", HALF];
    l.put("apps-data", DATA, Is::Files(own, files)).data = true;
    let files: &[&str] = &[
        "job.plist",
        "machine.json",
        "size.json",
        "image.json",
        "*.log*",
        HALF,
    ];
    l.put("apps-data", DATA, Is::Files(linux, files)).data = true;

    l.data();
    l.system(WINDOW_OPEN, WINDOW);
    let library = |c: &&Called| {
        [
            format!("WebKit/{}", c.mac_app),
            format!("Caches/{}", c.mac_app),
            format!("HTTPStorages/{}", c.mac_app),
            format!("Application Support/{}", c.mac_app),
            format!("Saved Application State/{}.savedState", c.mac_app),
        ]
        .map(|f| format!("Library/{f}"))
    };
    let window: Vec<_> = called::here().iter().flat_map(library).collect();
    l.user(
        |c| format!("Library/Application Support/{}", c.folder),
        |c| format!("Library/Logs/{}", c.folder),
        &window,
    );
    for home in &w.homes {
        l.home = Some(home.clone());
        for c in called::here() {
            for name in [
                format!("Preferences/{}.plist", c.mac_app),
                format!("HTTPStorages/{}.binarycookies", c.mac_app),
            ] {
                let file = home.join("Library").join(name);
                l.put("window", WINDOW, Is::File(file));
            }
        }
        let runners = home.join(".daedalus-runners");
        l.put("runners-user", RUNNERS, Is::Folder(runners));
        l.home = None;
    }
    l.system("app-dragged", PROGRAM);
    // The old one is in the data folder, whatever that is called by now.
    let new = w.at("/Library/Application Support").join(NEW.folder);
    let mut all = vec![(&OLD, &w.config)];
    if both() {
        all.insert(0, (&NEW, &new));
    }
    for (_, folder) in &all {
        l.put("program", PROGRAM, Is::Folder(folder.join(".update")));
    }
    l.last_of_data(w.at("/Library/Application Support").join(OLD.folder));
    for (c, folder) in all {
        let command = w.at("/usr/local/bin").join(c.service);
        l.put("program", PROGRAM, Is::Link(command, folder.clone()));
        let app = folder.join(format!("{}.app", c.app));
        l.put("program", PROGRAM, Is::Folder(app));
    }
    if both() {
        // The old command stays after a move, and leads to the new app.
        let old = w.at("/usr/local/bin").join(OLD.service);
        l.put("program", PROGRAM, Is::Link(old, new.clone()));
    }
    l.put("program", PROGRAM, Is::Files(w.config.clone(), &[]));
    if both() {
        l.put("program", PROGRAM, Is::Files(new, PROGRAM_FILES));
    }
    let program = l.programs_folders();
    l.shared(program);
    l.all
}

pub fn windows(w: &Where) -> Vec<Thing> {
    let mut l = List {
        w,
        all: vec![],
        home: None,
        windows: true,
    };
    l.system(JOBS, STARTS);
    l.system("registry", STARTS);
    let menu = w.at("ProgramData/Microsoft/Windows/Start Menu/Programs");
    for c in called::here() {
        let menu = menu.join(format!("{}.lnk", c.app));
        l.put("units", STARTS, Is::File(menu));
    }
    l.data();
    l.system(WINDOW_OPEN, WINDOW);
    l.user(
        |c| format!("AppData/Local/{}", c.folder),
        |c| format!("AppData/Local/{}/logs", c.folder),
        &[concat!("AppData/Local/", names::mac_app!()).into()],
    );
    l.last_of_data(w.at("ProgramData").join(OLD.folder));
    let new = w.at("Program Files").join(NEW.folder);
    let old = w.at("Program Files").join(OLD.folder);
    let all: [(&PathBuf, &'static [&'static str]); 5] = [
        (&new, programs!(concat!(names::new_window!(), ".exe"))),
        (&new, PROGRAM_FILES),
        (&new, programs!(concat!(names::new_service!(), ".exe"))),
        (&old, programs!(concat!(names::tray!(), ".exe"))),
        (&old, programs!(concat!(names::service!(), ".exe"))),
    ];
    for (bin, names) in all.into_iter().filter(|(bin, _)| both() || *bin != &new) {
        l.put("program", PROGRAM, Is::Files(bin.clone(), names));
    }
    l.all
}

/// This computer's.
pub fn here(w: &Where) -> Vec<Thing> {
    if cfg!(target_os = "macos") {
        macos(w)
    } else if cfg!(windows) {
        windows(w)
    } else {
        linux(w)
    }
}

/// The path a thing is at, if it has one.
pub fn path(is: &Is) -> Option<&Path> {
    match is {
        Is::File(p)
        | Is::Link(p, _)
        | Is::Folder(p)
        | Is::Files(p, _)
        | Is::Shared(p)
        | Is::Tools { root: p, .. } => Some(p),
        Is::System => None,
    }
}
