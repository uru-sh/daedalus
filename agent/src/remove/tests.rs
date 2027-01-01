//! The removal over a folder that stands for a computer's whole disk: each of
//! the three systems' lists, on Linux. What the system itself holds is a fake
//! here; the real one is in the virtual machine (nix/tests/vm/remove*).

use std::cell::Cell;
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use super::list::{linux, macos, windows, Is, Thing, Where, MADE, MARKER, WINDOW_OPEN};
use super::wipe::{self, Why};
use super::{go, look, marker, note_made_at, Choice, Goes, Outcome, System};
use crate::called::{Called, NEW, OLD};

thread_local! {
    /// The line of the list before which the power goes.
    static CUT: Cell<Option<usize>> = const { Cell::new(None) };
}

pub(super) fn cut() {
    if let Some(n) = CUT.get() {
        assert!(n > 0, "the power went");
        CUT.set(Some(n - 1));
    }
}

/// What the system was asked, and what it refuses.
#[derive(Default)]
struct Fake {
    asked: Vec<String>,
    refuses: Option<&'static str>,
}

impl System for Fake {
    fn gone(&mut self, id: &str, keep: bool) -> Result<(), Why> {
        self.asked
            .push(format!("{id}{}", if keep { " keep" } else { "" }));
        match self.refuses == Some(id) {
            true => Err(Why::Failed("no".into())),
            false => Ok(()),
        }
    }

    fn goes(&self, id: &str) -> Option<Goes> {
        (id == "packages").then(|| Goes {
            names: vec!["podman".into(), "passt".into()],
            bytes: 1,
            stays: vec!["/etc/a.conf, which was changed".into()],
        })
    }
}

type List = fn(&Where) -> Vec<Thing>;

/// Gone with the test, whatever became of it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = format!("daedalus-remove-{}", crate::util::mint_id());
        let at = std::env::temp_dir().join(name);
        std::fs::create_dir(&at).unwrap();
        Self(at)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A computer with everything of ours on it, and much that is not.
struct Disk {
    dir: Folder,
    w: Where,
    list: List,
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

const RECORD: &str =
    r#"{"folders":{"/var/lib/uru-apps/apps/notes/data":{"app":"notes","owner":null}}}"#;

fn disk(which: &str) -> Disk {
    disk_of(which, &OLD)
}

/// One that goes by `c`: with `NEW` it came from the old name (node/moving/).
fn disk_of(which: &str, c: &Called) -> Disk {
    let dir = Folder::new();
    let root = dir.0.clone();
    let (list, parent, homes): (List, &str, _) = match which {
        "linux" => (linux, "var/lib", "home"),
        "macos" => (macos, "Library/Application Support", "Users"),
        _ => (windows, "ProgramData", "Users"),
    };
    let named = |c: &Called| match which {
        "linux" => root.join(parent).join(c.service),
        _ => root.join(parent).join(c.folder),
    };
    let config = named(c);
    let homes: Vec<PathBuf> = ["ada", "bob"].map(|n| root.join(homes).join(n)).into();
    // Ada's folders were there before; Bob's home has nothing yet.
    for d in [
        ".config",
        ".local/share",
        ".cache",
        "Library/Logs",
        "AppData/Local",
    ] {
        write(&homes[0].join(d).join("someone-else/file"), "hers");
    }
    for d in [
        "etc/systemd/system/multi-user.target.wants/ssh.service",
        "etc/systemd/user/other.service",
        "usr/local/bin/other",
        "Library/LaunchDaemons/other.plist",
        "Applications/Other.app/file",
        "Program Files/Other/file",
        "ProgramData/Microsoft/Windows/Start Menu/Programs/Other.lnk",
        "mnt/photos/one.jpg",
    ] {
        write(&root.join(d), "theirs");
    }
    // She had a tool of the list, which she handed over.
    let codex = ["codex", "codex.cmd"][usize::from(which == "windows")];
    write(&homes[0].join(".local/bin").join(codex), "hers");
    std::fs::create_dir_all(&homes[1]).unwrap();
    let mut w = Where {
        config: config.clone(),
        data: config.clone(),
        root: root.clone(),
        homes,
        home: false,
        made: vec![],
    };
    let mut disk = Disk {
        w: w.clone(),
        dir,
        list,
    };
    disk.w = w.clone();
    let before = disk.all();
    if which == "linux" {
        for home in &w.homes {
            note_made_at(which, &w.data, &root, Some(home)).unwrap();
        }
        w.made = super::made(&w.data);
        assert!(!w.made.is_empty());
    }
    disk.w = w;
    if c.is_new() {
        std::fs::create_dir_all(&config).unwrap();
        std::os::unix::fs::symlink(&config, named(&OLD)).unwrap();
    }
    disk.install();
    assert!(disk.all().is_superset(&before));
    std::fs::write(
        root.join("before.json"),
        serde_json::to_vec(&before).unwrap(),
    )
    .unwrap();
    disk
}

/// A tool of the list, in place of the copy that was there.
fn put_codex(root: &Path, bin: &Path, windows: bool) {
    let spot = daedalus_tools::place::Spot {
        root: root.into(),
        bin: bin.into(),
        windows,
        local: None,
    };
    let tool = daedalus_tools::find("codex").unwrap();
    let system = daedalus_tools::file::here().unwrap();
    write(&spot.program(tool, system, "1.0.0").unwrap(), "ours");
    let mut hands = daedalus_tools::place::Hands {
        fetch: &mut |_| panic!("it is there"),
        ask: &|_| Some("1.0.0".into()),
        busy: &|_| false,
        step: &mut |_| {},
    };
    let over = matches!(spot.stands(tool), daedalus_tools::place::Stands::Others(_));
    spot.put(tool, system, "1.0.0", over, &mut hands).unwrap();
}

/// A path with one of our two names in it.
fn named_ours(path: &str) -> bool {
    ["aedalus", "uru", "Uru"].iter().any(|n| path.contains(n))
}

impl Disk {
    fn things(&self) -> Vec<Thing> {
        (self.list)(&self.w)
    }

    /// Something at every line of the list.
    fn install(&self) {
        for t in self.things() {
            match &t.is {
                Is::File(p) if p.ends_with(MARKER) || p.ends_with(MADE) => {}
                Is::File(p) => write(p, "ours"),
                // The one a move left is there.
                Is::Link(p, into) if std::fs::read_link(p).is_ok_and(|to| to == *into) => {}
                Is::Link(p, into) => {
                    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                    let _ = std::fs::remove_file(p);
                    std::os::unix::fs::symlink(into.join("bin/daedalus-agent"), p).unwrap();
                }
                Is::Folder(p) => {
                    write(&p.join("a/b/file"), "ours");
                    // A link in a folder of ours to a person's.
                    let _ = std::os::unix::fs::symlink(
                        self.w.root.join("mnt/photos"),
                        p.join("a/link"),
                    );
                }
                Is::Files(p, names) => {
                    for n in *names {
                        write(&p.join(n.replace('*', "x")), "ours");
                    }
                }
                Is::Tools { root, bin, windows } => put_codex(root, bin, *windows),
                Is::Shared(_) | Is::System => {}
            }
        }
        write(&self.w.data.join("containers/state.json"), RECORD);
        write(&self.w.data.join("containers/copies.json"), "[]");
    }

    /// Every path there is, below the folder that stands for the disk.
    fn all(&self) -> BTreeSet<String> {
        fn walk(at: &Path, root: &Path, all: &mut BTreeSet<String>) {
            for e in std::fs::read_dir(at).unwrap().flatten() {
                let p = e.path();
                all.insert(p.strip_prefix(root).unwrap().display().to_string());
                if e.file_type().unwrap().is_dir() {
                    walk(&p, root, all);
                }
            }
        }
        let mut all = BTreeSet::new();
        walk(&self.dir.0, &self.dir.0, &mut all);
        all.remove("before.json");
        all
    }

    fn before(&self) -> BTreeSet<String> {
        let text = std::fs::read(self.w.root.join("before.json")).unwrap();
        let mut all: BTreeSet<String> = serde_json::from_slice(&text).unwrap();
        // The folders that hold ours and are the system's, made by `install`
        // here and there on every real one.
        for t in self.things() {
            let ours = |p: &Path| p.starts_with(&self.w.config);
            if let Some(p) = super::list::path(&t.is).filter(|p| !ours(p) && t.home.is_none()) {
                for a in p.ancestors().skip(1) {
                    if let Ok(a) = a.strip_prefix(&self.w.root) {
                        let a = a.display().to_string();
                        let own = named_ours(&a) || self.w.made.iter().any(|m| m.ends_with(&a));
                        if !a.is_empty() && !own {
                            all.insert(a);
                        }
                    }
                }
            }
        }
        for a in self.w.config.ancestors().skip(1) {
            if let Ok(a) = a.strip_prefix(&self.w.root) {
                all.insert(a.display().to_string());
            }
        }
        all.remove("");
        all
    }

    fn go(&self, choice: Choice, system: &mut Fake) -> anyhow::Result<Outcome> {
        go(&self.w, &self.things(), choice, system, &mut || {
            "told".into()
        })
    }

    /// What is there now that was not before, without the folders a home has
    /// from other programs' use too.
    fn left(&self) -> Vec<String> {
        let before = self.before();
        let left = self.all().into_iter().filter(|p| !before.contains(p));
        let empty = |p: &String| {
            let at = self.w.root.join(p);
            let home = self.w.homes.iter().any(|h| at.starts_with(h));
            home && !named_ours(p) && at.is_dir()
        };
        left.filter(|p| !empty(p)).collect()
    }
}

const SYSTEMS: [&str; 3] = ["linux", "macos", "windows"];

#[test]
fn everything_leaves_what_was_there_before_and_nothing_else() {
    for which in SYSTEMS {
        let d = disk(which);
        assert!(d.left().len() > 30, "{which}");
        let out = d.go(Choice::Everything, &mut Fake::default()).unwrap();
        assert_eq!(out, Outcome::default(), "{which}");
        assert_eq!(d.left(), Vec::<String>::new(), "{which}");
        assert!(d.before().is_subset(&d.all()), "{which}: a person's went");
    }
}

/// Under its new name, with a link where its folder was: both go.
#[test]
fn a_computer_that_moved_is_as_empty_after() {
    for which in SYSTEMS {
        crate::called::pretend_bridge(&NEW);
        let d = disk_of(which, &NEW);
        let out = d.go(Choice::Everything, &mut Fake::default()).unwrap();
        assert_eq!(out, Outcome::default(), "{which}");
        assert_eq!(d.left(), Vec::<String>::new(), "{which}");
        assert!(d.before().is_subset(&d.all()), "{which}: a person's went");
    }
}

/// The copy a person handed over is hers again, whichever answer she gave; one
/// she put in its place since stays, and the older one with it.
#[test]
fn a_tool_that_was_there_before_comes_back() {
    for which in SYSTEMS {
        let bin = |d: &Disk| {
            let mut all = std::fs::read_dir(d.w.homes[0].join(".local/bin")).unwrap();
            all.next().unwrap().unwrap().path()
        };
        let d = disk(which);
        assert_ne!(std::fs::read_to_string(bin(&d)).unwrap(), "hers");
        d.go(Choice::KeepData, &mut Fake::default()).unwrap();
        assert_eq!(std::fs::read_to_string(bin(&d)).unwrap(), "hers", "{which}");
        let d = disk(which);
        let at = bin(&d);
        std::fs::write(&at, "her newer one").unwrap();
        let out = d.go(Choice::Everything, &mut Fake::default()).unwrap();
        assert_eq!((out.failed.len(), out.stays.len()), (0, 1), "{out:?}");
        assert!(out.stays[0].1.contains("the copy you had of codex"));
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "her newer one");
    }
}

/// On Linux the shared folders too: Bob had none, and has none again.
#[test]
fn the_folders_install_made_go_when_nothing_is_in_them() {
    let d = disk("linux");
    // Ada's program put something in one of them since.
    let kept = d.w.root.join("home/ada/.config/systemd/user/hers.service");
    write(&kept, "hers");
    d.go(Choice::Everything, &mut Fake::default()).unwrap();
    assert_eq!(std::fs::read_dir(&d.w.homes[1]).unwrap().count(), 0);
    assert!(kept.exists());
    let wants = kept.with_file_name("default.target.wants");
    assert!(!wants.exists());
}

#[test]
fn keep_my_data_leaves_only_what_the_apps_keep() {
    for which in SYSTEMS {
        let d = disk(which);
        let out = d.go(Choice::KeepData, &mut Fake::default()).unwrap();
        assert_eq!(out, Outcome::default(), "{which}");
        let data: Vec<PathBuf> = d
            .things()
            .iter()
            .filter(|t| t.data)
            .filter_map(|t| super::list::path(&t.is).map(PathBuf::from))
            .collect();
        for p in d.left() {
            let at = d.w.root.join(&p);
            let kept = data.iter().any(|k| at.starts_with(k) || k.starts_with(&at));
            assert!(kept, "{which}: {p} is left");
        }
        // Where the next install reads it.
        let record = d.w.data.join("containers");
        assert_eq!(super::containers::load(&record).unwrap().folders.len(), 1);
        assert!(record.join("secrets/a/b/file").exists());
        assert!(record.join("places.json").exists());
        assert!(!record.join("on").exists());
        // And everything can still be said afterwards, by the next one.
        d.install();
        d.go(Choice::Everything, &mut Fake::default()).unwrap();
        assert_eq!(d.left(), Vec::<String>::new(), "{which}");
    }
}

/// With no app that keeps anything, what is left is the models and the home,
/// and it was said so; with none of those there is nothing to keep.
#[test]
fn what_is_kept_is_what_was_said() {
    for (gone, kept) in [
        (&[][..], &[super::list::MODEL_FILES, super::list::HOME][..]),
        (
            &["var/lib/daedalus-agent/home"],
            &[super::list::MODEL_FILES],
        ),
        (
            &[
                "var/lib/daedalus-agent/home",
                "var/lib/private/lemonade",
                "var/lib/lemonade",
            ],
            &[],
        ),
    ] {
        let d = disk("linux");
        for path in ["var/lib/daedalus-agent/containers/secrets"]
            .iter()
            .chain(gone)
        {
            wipe::all(&d.w.root.join(path))
                .or_else(|_| wipe::file(&d.w.root.join(path)))
                .unwrap();
        }
        write(&d.w.data.join("containers/state.json"), "{}");
        let mut system = Fake::default();
        let said = look(&d.w, &d.things(), &system, None).data;
        let what: Vec<&str> = said.iter().map(|l| l.what.as_str()).collect();
        assert_eq!(what, kept);
        d.go(Choice::KeepData, &mut system).unwrap();
        let at: Vec<PathBuf> = said.iter().flat_map(|l| &l.at).map(PathBuf::from).collect();
        for p in d.left() {
            let p = d.w.root.join(p);
            assert!(
                at.iter().any(|a| p.starts_with(a) || a.starts_with(&p)),
                "{p:?}"
            );
        }
        assert!(at.iter().all(|a| wipe::there(a)));
        // The apps' account goes: they keep nothing.
        assert!(system.asked.contains(&"apps-running".to_string()));
        assert!(system.asked.contains(&"apps-account".to_string()));
    }
}

/// What the small Linux of a Mac writes beside its disk (os/macos/linux.rs).
#[test]
fn nothing_of_a_mac_s_small_linux_stays() {
    let d = disk("macos");
    for file in ["job.plist", "machine.json", "size.json", "image.json"] {
        write(&d.w.data.join("linux").join(file), "ours");
    }
    d.go(Choice::Everything, &mut Fake::default()).unwrap();
    assert!(!wipe::there(&d.w.data.join("linux")));
}

/// The way in from the internet is no data: its key goes with either answer.
#[test]
fn the_way_in_from_the_internet_goes_with_its_key() {
    for (which, beside) in [("linux", "opt/daedalus-agent/way-in"), ("macos", "")] {
        let d = disk(which);
        let (own, program) = (d.w.data.join("way-in"), d.w.root.join(beside));
        write(&own.join("key"), "a key");
        write(&d.w.data.join("way-in.lock"), "");
        write(&program.join("way-in"), "its program");
        let mut system = Fake::default();
        d.go(Choice::KeepData, &mut system).unwrap();
        assert!(system.asked.contains(&"way-in keep".to_string()));
        assert!(!wipe::there(&own), "{which}");
        assert!(beside.is_empty() || !wipe::there(&program));
        assert!(!wipe::there(&d.w.data.join("way-in.lock")));
    }
}

/// What is at Cloudflare is out of reach from here, and the person hears it:
/// before, and at the end.
#[test]
fn the_tunnel_at_cloudflare_is_said_to_stay() {
    for which in ["linux", "macos"] {
        let d = disk(which);
        let said = || {
            let p = look(&d.w, &d.things(), &Fake::default(), None);
            let end = super::ended(Choice::Everything, &p, &super::Outcome::default()).unwrap();
            let before = p.stays.iter().any(|s| s.contains("at Cloudflare"));
            assert_eq!(before, end.contains("at Cloudflare"));
            before
        };
        assert!(!said(), "{which}");
        write(&d.w.data.join("way-in/wanted.json"), "{}");
        assert!(said(), "{which}");
    }
}

/// The system's own packages, by their names, and what of them stays.
#[test]
fn packages_are_named_before_they_go() {
    let d = disk("linux");
    let p = look(&d.w, &d.things(), &Fake::default(), None);
    let packages = p.goes.iter().find(|l| l.what == super::list::PACKAGES);
    assert_eq!(packages.unwrap().at, ["podman passt"]);
    assert!(p
        .stays
        .contains(&"/etc/a.conf, which was changed.".to_string()));
}

/// A record that cannot be read is no reason to think there is no data.
#[test]
fn a_damaged_record_keeps_the_data_and_does_not_stop_the_rest() {
    let d = disk("linux");
    write(&d.w.data.join("containers/state.json"), "not json");
    std::fs::remove_dir_all(d.w.data.join("containers/secrets")).unwrap();
    d.go(Choice::KeepData, &mut Fake::default()).unwrap();
    assert!(d.w.root.join("var/lib/uru-apps/apps/a/b/file").exists());
    let d = disk("linux");
    write(&d.w.data.join("containers/state.json"), "not json");
    d.go(Choice::Everything, &mut Fake::default()).unwrap();
    assert_eq!(d.left(), Vec::<String>::new());
}

#[test]
fn a_power_cut_on_linux_is_finished_when_asked_again() {
    a_power_cut("linux");
}

#[test]
fn a_power_cut_on_a_mac_is_finished_when_asked_again() {
    a_power_cut("macos");
}

#[test]
fn a_power_cut_on_windows_is_finished_when_asked_again() {
    a_power_cut("windows");
}

/// Before every line of the list, with either answer.
fn a_power_cut(which: &str) {
    {
        for choice in [Choice::KeepData, Choice::Everything] {
            let whole = disk(which);
            whole.go(choice, &mut Fake::default()).unwrap();
            let whole = whole.left();
            let mut told = 0;
            for at in 0.. {
                let d = disk(which);
                CUT.set(Some(at));
                let mut tell = || {
                    told += 1;
                    "told".to_string()
                };
                let cut = catch_unwind(AssertUnwindSafe(|| {
                    go(&d.w, &d.things(), choice, &mut Fake::default(), &mut tell).unwrap()
                }));
                CUT.set(None);
                if cut.is_ok() {
                    break;
                }
                // Until its own word goes, it is known what was chosen.
                if d.w.config.join(MARKER).exists() {
                    assert_eq!(
                        look(&d.w, &d.things(), &Fake::default(), None).began,
                        Some(choice)
                    );
                }
                let mut never = || "told twice".to_string();
                let marked = marker(&d.w.config).is_some();
                let again = go(&d.w, &d.things(), choice, &mut Fake::default(), &mut never);
                assert_eq!(again.unwrap(), Outcome::default(), "{which} {at}");
                assert_eq!(d.left(), whole, "{which} cut before line {at}");
                assert!(marked || at > 10);
            }
            assert!(told > 20);
        }
    }
}

/// The first word cannot be written: nothing is touched, nobody is told.
#[test]
fn a_disk_that_cannot_be_written_loses_nothing() {
    let d = disk("linux");
    // A folder where the word goes stands for it: root writes through modes.
    std::fs::create_dir_all(d.w.config.join(MARKER).join("x")).unwrap();
    let before = d.all();
    let mut system = Fake::default();
    let e = go(
        &d.w,
        &d.things(),
        Choice::Everything,
        &mut system,
        &mut || panic!("the home was told"),
    );
    assert!(format!("{:#}", e.unwrap_err()).contains("nothing was removed"));
    assert_eq!(d.all(), before);
    assert!(system.asked.is_empty());
}

#[test]
fn what_cannot_be_stopped_is_not_removed() {
    let d = disk("linux");
    let before = d.all();
    let mut system = Fake {
        refuses: Some("jobs"),
        ..Default::default()
    };
    let e = d
        .go(Choice::Everything, &mut system)
        .unwrap_err()
        .to_string();
    assert!(e.contains("nothing of it was removed"), "{e}");
    let mut after = d.all();
    assert!(after.remove(&format!("var/lib/daedalus-agent/{MARKER}")));
    assert_eq!(after, before);
}

/// Something of ours stays: the window and the program stay too, to ask again.
#[test]
fn what_failed_can_be_asked_again() {
    let d = disk("linux");
    let taking = d.w.data.join(super::list::TAKING);
    write(&taking, "{}");
    let adding = d.w.data.join(super::list::ADDING);
    write(&adding, "");
    let mut system = Fake {
        refuses: Some("packages"),
        ..Default::default()
    };
    let out = d.go(Choice::Everything, &mut system).unwrap();
    assert_eq!(out.failed, [(super::list::PACKAGES.into(), "no".into())]);
    assert!(!system.asked.contains(&WINDOW_OPEN.to_string()));
    assert!(d
        .w
        .root
        .join("opt/daedalus-agent/bin/daedalus-agent")
        .exists());
    assert!(taking.exists(), "what was to go is forgotten");
    assert!(adding.exists(), "that an install was cut is forgotten");
    assert!(marker(&d.w.config).is_some());
    let said = super::ended(Choice::Everything, &Default::default(), &out);
    assert!(said.unwrap_err().to_string().contains("run this again"));
    d.go(Choice::Everything, &mut Fake::default()).unwrap();
    assert_eq!(d.left(), Vec::<String>::new());
}

/// A link that was planted is never followed, wherever it is.
#[test]
fn a_planted_link_leads_nowhere() {
    let d = disk("linux");
    let secret = d.w.root.join("mnt/photos");
    // In the place of a whole folder of ours, of a home's, and of a file.
    let apps = d.w.root.join("var/lib/uru-apps/apps");
    std::fs::remove_dir_all(&apps).unwrap();
    std::os::unix::fs::symlink(&secret, &apps).unwrap();
    let state = d.w.homes[0].join(".local/state");
    write(
        &d.w.root.join("mnt/elsewhere/daedalus-agent/jobs/keep"),
        "theirs",
    );
    std::fs::remove_dir_all(&state).unwrap();
    std::os::unix::fs::symlink(d.w.root.join("mnt/elsewhere"), &state).unwrap();
    let key = d.w.data.join("identity.key");
    std::fs::remove_file(&key).unwrap();
    std::os::unix::fs::symlink(secret.join("one.jpg"), &key).unwrap();

    let out = d.go(Choice::Everything, &mut Fake::default()).unwrap();
    assert!(out.failed.is_empty());
    assert!(secret.join("one.jpg").exists());
    assert!(d
        .w
        .root
        .join("mnt/elsewhere/daedalus-agent/jobs/keep")
        .exists());
    // The two that stand where a folder of ours was stay, and are said.
    assert!(wipe::is_link(&apps) && wipe::is_link(&state) && !wipe::there(&key));
    let said: Vec<&String> = out.stays.iter().map(|(at, _)| at).collect();
    assert!(said.iter().any(|at| at.ends_with("uru-apps/apps")));
    assert!(said
        .iter()
        .any(|at| at.contains(".local/state/daedalus-agent")));
}

/// What a person put into a folder of ours stays, and the folder with it.
#[test]
fn a_file_of_a_person_stays_and_is_said() {
    let d = disk("linux");
    let hers = d.w.data.join("my notes.txt");
    write(&hers, "hers");
    // The command's name, used by somebody else.
    let cli = d.w.root.join("usr/local/bin/daedalus-agent");
    std::fs::remove_file(&cli).unwrap();
    std::os::unix::fs::symlink("/somewhere/else", &cli).unwrap();
    let said = look(&d.w, &d.things(), &Fake::default(), None)
        .stays
        .join("\n");
    assert!(said.contains("my notes.txt"), "{said}");
    let out = d.go(Choice::Everything, &mut Fake::default()).unwrap();
    assert!(out.failed.is_empty());
    assert_eq!(out.stays.len(), 1, "{out:?}");
    assert!(out.stays[0].1.contains("my notes.txt"));
    assert!(hers.exists() && wipe::is_link(&cli));
    assert_eq!(std::fs::read_dir(&d.w.data).unwrap().count(), 1);
}

#[test]
fn before_it_begins_it_says_what_goes_and_what_stays() {
    let d = disk("linux");
    write(
        &d.w.data.join("containers/places.json"),
        r#"{"films":{"library":{"at":"/mnt/films","disk":null}}}"#,
    );
    let p = look(&d.w, &d.things(), &Fake::default(), None);
    assert_eq!(p.began, None);
    let what: Vec<&str> = p.goes.iter().map(|l| l.what.as_str()).collect();
    assert!(what.contains(&super::list::PROGRAM) && what.contains(&super::list::LOGS));
    // What the apps keep, the models, and the home this computer keeps.
    let data: Vec<&str> = p.data.iter().map(|l| l.what.as_str()).collect();
    assert_eq!(
        data,
        [
            super::list::DATA,
            super::list::MODEL_FILES,
            super::list::HOME
        ]
    );
    assert!(p.data.iter().any(|l| l.bytes > 0));
    assert!(p.stays.iter().any(|s| s.starts_with("/mnt/films, ")));
    let text = super::words(&p);
    for word in ["This goes", "Your data", "This stays", "/mnt/films"] {
        assert!(text.contains(word), "{text}");
    }
}

#[test]
fn the_others_in_the_home_are_said_first() {
    use crate::who::Kind::{Computer, Device};
    assert!(super::home_with(&[]).contains("No other computer"));
    let said = super::home_with(&[Computer, Device, Computer]);
    assert!(
        said.contains("2 other computers and 1 phone belong to it"),
        "{said}"
    );
    assert!(said.contains("join a home again"));
}

#[test]
fn only_a_known_folder_is_believed_to_be_made_here() {
    let made = ["/opt", "/etc", "/home/ada", "/home/ada/.local/state"].map(PathBuf::from);
    let homes = ["/home/ada".into()];
    let known = super::known("linux", made.into(), Path::new("/"), &homes);
    assert_eq!(known, ["/opt", "/home/ada/.local/state"].map(PathBuf::from));
}

#[test]
fn homes_are_read_from_the_accounts() {
    let text = "root:x:0:0::/root:/bin/sh\nbin:x:1:1::/:/x\nada:x:1000:100::/home/ada:/bin/sh\n\
                nobody:x:65534:65534::/nonexistent:/x\nodd:x:1001:1::/:/bin/sh\n";
    assert_eq!(
        super::homes_in(text),
        ["/home/ada", "/root"].map(PathBuf::from)
    );
}

#[test]
fn windows_is_told_only_a_path() {
    let line = super::windows_later(r"C:\Program Files\daedalus-agent\daedalus-agent.exe").unwrap();
    assert!(line.contains(r#"del /f /q "C:\Program Files\daedalus-agent\daedalus-agent.exe""#));
    assert!(line.contains(r#"rd "C:\Program Files\daedalus-agent""#));
    assert!(!line.contains("/s"));
    assert_eq!(super::windows_later(r#"C:\a" & del C:\x"#), None);
    assert_eq!(super::windows_later(r"C:\%PATH%\x.exe"), None);
}

#[cfg(target_os = "linux")]
#[test]
fn what_is_mounted_inside_is_somebody_s() {
    let text = "21 1 8:2 / / rw - ext4 /dev/sda2 rw\n\
                30 21 8:17 / /var/lib/uru-apps/apps/films/library rw - ext4 /dev/sdb1 rw\n";
    let at = wipe::mounted_in(text, Path::new("/var/lib/uru-apps/apps"));
    assert_eq!(at, Some("/var/lib/uru-apps/apps/films/library".into()));
    assert_eq!(
        wipe::mounted_in(text, Path::new("/var/lib/uru-apps/cache")),
        None
    );
}

#[test]
fn room_is_said_as_a_person_reads_it() {
    assert_eq!(super::room(0), "0 KB");
    assert_eq!(super::room(4096), "5 KB");
    assert_eq!(super::room(2_400_000), "2.4 MB");
    assert_eq!(super::room(87_000_000_000), "87 GB");
}

/// Before the release that is the bridge, what goes by the new name is somebody else's.
#[test]
fn a_strangers_uru_stays_while_it_is_off() {
    crate::called::pretend(&OLD);
    let all: [(&str, &[&str]); 3] = [
        (
            "linux",
            &[
                "etc/systemd/system/uru.service",
                "etc/systemd/system/multi-user.target.wants/uru.service",
                "etc/systemd/user/uru-session.service",
                "etc/xdg/autostart/uru-window.desktop",
                "opt/uru/bin/uru",
                "opt/uru/move.json",
                "home/ada/.config/systemd/user/default.target.wants/uru-session.service",
                "home/ada/.local/state/uru/kept/hers",
            ],
        ),
        (
            "macos",
            &[
                "Library/LaunchDaemons/sh.uru.service.plist",
                "Library/LaunchAgents/sh.uru.window.plist",
                "Library/Application Support/Uru/Uru.app/hers",
                "Library/Application Support/Uru/.update/hers",
                "Library/Application Support/Uru/answer.json",
                "Users/ada/Library/Application Support/Uru/jobs/hers",
                "Users/ada/Library/Caches/sh.uru.window/hers",
                "Users/ada/Library/Preferences/sh.uru.window.plist",
            ],
        ),
        (
            "windows",
            &[
                "Program Files/Uru/uru.exe",
                "Program Files/Uru/uru-window.exe",
                "Program Files/Uru/move.json",
                "ProgramData/Microsoft/Windows/Start Menu/Programs/Uru.lnk",
                "Users/ada/AppData/Local/Uru/kept/hers",
            ],
        ),
    ];
    for (which, theirs) in all {
        let d = disk(which);
        for p in theirs {
            write(&d.w.root.join(p), "a stranger's");
        }
        let command = d.w.root.join("usr/local/bin/uru");
        let to = d.w.root.join("opt/uru/bin/uru");
        #[cfg(unix)]
        std::os::unix::fs::symlink(to, &command).unwrap();
        d.go(Choice::Everything, &mut Fake::default()).unwrap();
        for p in theirs {
            assert!(d.w.root.join(p).exists(), "{which}: {p} is gone");
        }
        #[cfg(unix)]
        assert!(std::fs::symlink_metadata(&command).is_ok(), "{which}");
    }
}
