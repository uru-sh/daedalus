//! The rules one at a time, each on a pretend computer at one step.

use super::super::{answers, holds, may_install_beside, not_yet, stays_for, REST, STEADY};
use super::*;
use crate::claude::{ClaudeState, Report, Session};
use crate::core::facts::Facts;
use crate::core::role::Role;
use crate::core::shared::Shared;

/// A computer at `step`, with both services there and nobody to start them.
struct At(World);

impl std::ops::Deref for At {
    type Target = World;
    fn deref(&self) -> &World {
        &self.0
    }
}

impl Drop for At {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0 .0);
    }
}

fn record(step: Step, begun: bool, tries: u32) -> Record {
    Record {
        step,
        version: crate::VERSION.into(),
        tries,
        at: 0,
        begun,
        home: false,
        why: None,
    }
}

fn at(r: Option<Record>) -> At {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("uru-rule-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let w = World(dir);
    for d in ["data-old", "programs-old", "programs-new"] {
        fs::create_dir_all(w.at(d)).unwrap();
    }
    fs::write(w.at("data-old/identity.key"), KEY).unwrap();
    fs::write(w.program("old"), "a program").unwrap();
    for flag in ["new-is-broken", "nobody-starts", "unit-old"] {
        w.write(flag, "");
    }
    if let Some(r) = r {
        let text = serde_json::to_string(&r).unwrap();
        fs::write(w.at("programs-new/move.json"), text).unwrap();
        w.write("unit-new", "");
    }
    At(w)
}

impl At {
    fn step(&self) -> Option<Step> {
        self.record().map(|r| r.step)
    }
    /// The record cannot be written: something is where its first half would go.
    fn full(&self, is: bool) {
        let at = self.at(&format!(
            "programs-new/.move.json.{}.tmp",
            std::process::id()
        ));
        match is {
            true => fs::create_dir(at).unwrap(),
            false => fs::remove_dir(at).unwrap(),
        }
    }
    fn hold(&self) -> File {
        let lock = Pretend(self.0.clone()).lock().unwrap();
        lock.expect("the lock is free")
    }
    /// Whether a start of the old one comes to work within `limit`.
    fn old_works(&self, limit: Duration) -> bool {
        let stop = Shutdown::new();
        let turn = {
            let (w, stop) = (self.0.clone(), stop.clone());
            std::thread::spawn(move || w.mover(stop).old_turn())
        };
        let end = Instant::now() + limit;
        while !turn.is_finished() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(3));
        }
        stop.stop();
        turn.join().unwrap() == Turn::Work
    }
}

const LONG: Duration = Duration::from_secs(10);
/// Longer than the new one is watched here.
const WATCHED: Duration = Duration::from_millis(1500);

#[test]
fn a_full_disk_before_the_hand_over_leaves_the_old_one_at_work() {
    let w = at(Some(record(Step::Handing, false, 0)));
    w.full(true);
    assert!(w.old_works(LONG), "nobody works");
    assert!(w.has("data-old/identity.key") && !w.has("data-new"));
    // With room again it takes the new one away, and tries another day.
    w.full(false);
    w.mover(Shutdown::new()).tidy();
    assert_eq!(w.step(), Some(Step::Gone));
    assert!(!w.has("unit-new"));
}

#[test]
fn a_full_disk_after_the_hand_over_leaves_the_one_with_the_lock_at_work() {
    // The new one works and cannot say so: it is not stopped for that.
    let w = at(Some(record(Step::Handed, true, 0)));
    w.full(true);
    let held = w.hold();
    assert!(!w.old_works(WATCHED), "two would work");
    assert!(!w.has("was-stopped-new"), "the one that works was stopped");
    // It does not: this one does, and says it once it can.
    drop(held);
    assert!(w.old_works(LONG), "nobody works");
    w.full(false);
    w.mover(Shutdown::new()).tidy();
    assert_eq!(w.step(), Some(Step::Gone));
}

#[test]
fn the_old_one_takes_nothing_back_from_a_holder_of_the_lock() {
    let w = at(Some(record(Step::Handed, true, 0)));
    let held = w.hold();
    assert!(!w.old_works(WATCHED), "two would work");
    assert_eq!(w.step(), Some(Step::Handed));
    drop(held);
    assert!(w.old_works(LONG));
    assert_eq!(w.step(), Some(Step::Gone));
}

#[test]
fn it_does_not_begin_on_a_disk_that_is_almost_full() {
    let w = at(None);
    w.write("full", "");
    let e = w.mover(Shutdown::new()).begin(crate::VERSION, false);
    let e = e.unwrap_err().to_string();
    assert!(e.contains("almost full"), "{e}");
    assert!(w.record().is_none() && !w.has("unit-new"));
}

#[test]
fn a_hand_over_that_was_cut_counts_and_the_third_is_the_last() {
    let w = at(Some(record(Step::Handing, true, 0)));
    assert!(w.old_works(LONG));
    let r = w.record().unwrap();
    assert_eq!((r.step, r.tries), (Step::Wait, 1));
    assert!(!w.has("data-new"), "it was handed over again");

    let w = at(Some(record(Step::Handing, true, TRIES - 1)));
    assert!(w.old_works(LONG));
    assert_eq!(w.step(), Some(Step::Gone));
    assert!(!w.has("unit-new"));
}

#[test]
fn a_service_is_what_stands_in_the_way_of_an_install_and_not_a_folder() {
    let w = at(None);
    let others = |new| w.mover(Shutdown::new()).others(new);
    // The new one's data, kept when it was uninstalled.
    fs::create_dir_all(w.at("data-new")).unwrap();
    assert!(!others(false));
    assert!(others(true));
    w.write("unit-new", "");
    w.gone("unit-old");
    assert!(others(false));
    assert!(!others(true));
}

/// On Windows anybody may make a folder beside ours, or a link. Here only root can
/// make a file that is another's, so elsewhere the first half says nothing.
#[test]
fn a_folder_somebody_else_made_is_not_this_computers() {
    let w = at(None);
    let strange = w.at("data-new");
    fs::create_dir_all(&strange).unwrap();
    let key = strange.join("identity.key");
    fs::write(&key, "a stranger's").unwrap();
    if std::os::unix::fs::chown(&key, Some(1234), None).is_ok() {
        assert_eq!(w.folder(), w.at("data-old"));
        // Nor where the old one is gone: a new one begins without that key.
        assert!(crate::private::check_owner(&key).is_err());
    }
    // A link to a folder with a key that would pass.
    fs::remove_dir_all(&strange).unwrap();
    fs::create_dir_all(w.at("elsewhere")).unwrap();
    fs::write(w.at("elsewhere/identity.key"), "a stranger's").unwrap();
    std::os::unix::fs::symlink(w.at("elsewhere"), &strange).unwrap();
    assert_eq!(w.folder(), w.at("data-old"));
}

#[test]
fn no_release_that_moves_nothing_looks_at_the_new_folder() {
    let w = at(None);
    fs::create_dir_all(w.at("data-new")).unwrap();
    fs::write(w.at("data-new/identity.key"), KEY).unwrap();
    assert_eq!(w.folder(), w.at("data-new"));
    let is = crate::core::moving::one_folder(w.at("data-old"), w.at("data-new"));
    assert_eq!(is == w.at("data-new"), super::super::ON);
}

fn shared() -> Shared {
    Shared::new(
        Role::server(),
        Facts::default(),
        Default::default(),
        Default::default(),
        Shutdown::new(),
    )
}

fn link(s: &Shared, is: bool) {
    s.link.set_status(|l| {
        l.connected = is;
        l.state = Some(crate::link::LinkState::Approved);
    });
}

#[test]
fn the_new_one_works_once_it_answers_here_and_its_home_answers_it() {
    let s = shared();
    assert!(answers(Some(STEADY), false, &s));
    assert!(!answers(Some(STEADY / 2), false, &s) && !answers(None, false, &s));
    assert!(!answers(Some(STEADY), true, &s), "its home does not answer");
    link(&s, true);
    assert!(answers(Some(STEADY), true, &s));
}

#[test]
fn it_begins_when_nothing_would_be_lost() {
    let s = shared();
    let may = |home| not_yet(None, home, &s, 0).is_none();
    assert!(may(false));
    assert!(!may(true), "its home does not answer this one");
    link(&s, true);
    assert!(may(true));

    s.state.edit(|s| {
        s.probation = Some(crate::core::state::Probation {
            version: crate::VERSION.into(),
            from: "0.0.1".into(),
            ..Default::default()
        });
    });
    assert!(!may(true), "this version did not prove itself yet");
    s.state.edit(|s| s.probation = None);

    let session = |status: &str| {
        let session = Session {
            alive: true,
            status: Some(status.into()),
            ..Default::default()
        };
        let report = Report {
            state: ClaudeState::Running,
            sessions: vec![session],
            ..Default::default()
        };
        s.claude.take_report(report, &Default::default());
    };
    session("busy");
    assert!(!may(true), "Claude is at work");
    session("idle");
    assert!(may(true));

    s.runners.pretend(true);
    assert!(!may(true), "a build runs");
    s.runners.pretend(false);
    assert!(may(true), "a runner that waits for a job is none");
}

#[test]
fn only_our_own_link_to_our_own_folder_is_taken_for_the_old_one() {
    use crate::core::moving::our_link;
    use std::os::unix::fs::{symlink, PermissionsExt};
    let w = at(None);
    let me = crate::os::own_uid().unwrap();
    let (old, new, other) = (w.at("link"), w.at("data-new"), w.at("other"));
    let mode = |m| fs::set_permissions(&new, fs::Permissions::from_mode(m)).unwrap();
    for dir in [&new, &other] {
        fs::create_dir_all(dir).unwrap();
    }
    mode(0o755);
    assert!(!our_link(&old, &new, me), "nothing is there");
    symlink(&other, &old).unwrap();
    assert!(!our_link(&old, &new, me), "it leads elsewhere");
    fs::remove_file(&old).unwrap();
    symlink(&new, &old).unwrap();
    assert!(our_link(&old, &new, me));
    assert!(!our_link(&old, &new, me + 1), "somebody else made it");
    mode(0o777);
    assert!(!our_link(&old, &new, me), "anybody writes there");
    fs::remove_dir_all(&new).unwrap();
    symlink(&other, &new).unwrap();
    assert!(!our_link(&old, &new, me), "it leads on elsewhere");
}

/// Somebody's own folder in the new place gets another name, whatever is in it, and the
/// move goes on.
#[test]
fn a_full_folder_of_somebody_in_the_new_place_is_put_aside() {
    let w = at(Some(record(Step::Handing, false, 0)));
    fs::create_dir_all(w.at("data-new")).unwrap();
    fs::write(w.at("data-new/theirs"), "a stranger's").unwrap();
    w.mover(Shutdown::new())
        .let_go(&w.record().unwrap())
        .unwrap();
    assert_eq!(w.step(), Some(Step::Handed));
    assert!(w.has("data-new/identity.key") && !w.has("data-new/theirs"));
    let all = fs::read_dir(&w.0 .0).unwrap().flatten();
    let aside = all.filter(|e| {
        e.file_name()
            .to_string_lossy()
            .starts_with("data-new.aside-")
    });
    let aside: Vec<_> = aside.map(|e| e.path().join("theirs")).collect();
    assert_eq!(aside.len(), 1);
    assert_eq!(fs::read_to_string(&aside[0]).unwrap(), "a stranger's");
}

/// A try that was cut and cannot be begun again leaves nothing behind, keeps how often
/// it was, and keeps no update away.
#[test]
fn what_a_try_leaves_holds_back_no_update() {
    let w = at(Some(record(Step::Handing, true, 0)));
    assert!(w.old_works(LONG));
    w.write("full", "");
    assert!(!holds(&w.record().unwrap(), 0), "before anything is tidied");
    let mut m = w.mover(Shutdown::new());
    m.tidy();
    let r = w.record().unwrap();
    assert_eq!((r.step, r.tries), (Step::Gone, 1));
    assert!(r.why.is_some() && !w.has("unit-new"));
    assert!(m.begin(crate::VERSION, false).is_err());
    assert_eq!(w.record().unwrap(), r);

    let hour = REST.as_secs();
    for (step, now, is) in [
        (Step::Handing, 9 * hour, true),
        (Step::Handed, 9 * hour, true),
        (Step::Over, hour - 1, true),
        // The old one that cannot be taken away whole is no reason for ever.
        (Step::Over, hour, false),
        (Step::Wait, 0, false),
        (Step::Back, 0, false),
        (Step::Gone, 0, false),
    ] {
        assert_eq!(holds(&record(step, true, 0), now), is, "{step:?} {now}");
    }
}

#[test]
fn a_computer_that_stays_says_so_and_why() {
    assert_eq!(stays_for(None, None), None);
    let waits = Some("the disk is almost full".to_string());
    let said = stays_for(None, waits.clone()).unwrap();
    assert!(
        said.contains("Daedalus") && said.contains("the disk is almost full"),
        "{said}"
    );
    let with = |tries, version: &str| Record {
        why: Some("it was cut".into()),
        version: version.into(),
        ..record(Step::Gone, false, tries)
    };
    let said = stays_for(Some(&with(1, crate::VERSION)), waits).unwrap();
    assert!(
        said.contains("it was cut; the disk is almost full"),
        "{said}"
    );
    let said = stays_for(Some(&with(TRIES, crate::VERSION)), None).unwrap();
    assert!(
        said.contains("stays") && said.contains("it was cut"),
        "{said}"
    );
    // Another release begins anew.
    assert_eq!(stays_for(Some(&with(TRIES, "0.0.1")), None), None);
}

#[test]
fn none_is_installed_beside_the_service_of_the_other_name() {
    assert!(may_install_beside(true, || false).is_ok());
    let e = may_install_beside(true, || true).unwrap_err().to_string();
    assert!(e.contains("uninstall it first"), "{e}");
}

/// Where the rename is not one step with its link, a cut leaves none (Windows).
#[test]
fn whoever_starts_makes_the_link_that_is_missing() {
    let w = at(Some(record(Step::Handed, true, 0)));
    fs::rename(w.at("data-old"), w.at("data-new")).unwrap();
    assert_eq!(w.mover(Shutdown::new()).new_turn(), Turn::Work);
    assert_eq!(fs::read_link(w.at("data-old")).unwrap(), w.at("data-new"));
}

/// Before the release that moves, a record in the new folder is somebody else's: it is
/// not read. With the switch on the same record is, so this looks at the right place.
#[test]
fn nobody_asks_the_new_folder_while_it_is_off() {
    use super::super::{going_on, holds_updates, my_turn, AT};
    use crate::called::{both, pretend, pretend_bridge, OLD};
    let now = daedalus_core::time::unix().as_secs();
    let w = at(Some(Record {
        at: now,
        ..record(Step::Over, false, 0)
    }));
    AT.set(Some(Places {
        old: w.at("data-old"),
        new: w.at("data-new"),
        records: w.at("programs-new"),
        open_blocks: false,
    }));
    // Where it waits for its turn it does not wait: it was stopped already.
    let stop = Shutdown::new();
    stop.stop();
    let said = || [my_turn(&stop), !going_on(), !holds_updates()];
    pretend(&OLD);
    assert_eq!(said(), [true; 3]);
    assert!(may_install_beside(both(), || panic!("asked")).is_ok());
    pretend_bridge(&OLD);
    assert_eq!(said(), [false; 3]);
    AT.set(None);
}
