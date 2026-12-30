//! Going back, app by app, and what is said of it (copies.rs `go_back`).

use super::copies::*;
use super::versions::{list_with, move_on, moved, runs, with_list};
use super::*;
use crate::node::containers::{files, state::Stage};

/// `a` and `b`, each of a version of its own.
fn two(a: char, b: char) -> Plan {
    plan(&[("a", app("a", a)), ("b", app("b", b))])
}

#[test]
fn an_app_goes_back_to_its_own_copy_and_no_other_app_notices() {
    let f = Fake::new();
    run(&f, &two('a', 'a')).unwrap();
    run(&f, &two('c', 'a')).unwrap();
    run(&f, &two('c', 'd')).unwrap();
    assert_eq!(copies(&f), ["a", "a"], "the update of b leaves that of a");
    f.0.borrow_mut().data.by.insert(at("b"), "ad+NEW".into());
    let born = f.born("daedalus-b.web");
    // To the other one it does not go by itself, and says what it would cost.
    let why = f.runner().go_back("a", false).unwrap_err();
    assert!(why.contains("containers undo a with-copy"), "{why}");
    // What it goes back to does not have to be brought again.
    assert!(f.0.borrow().images.contains(&image('a')));
    f.runner().go_back("a", true).unwrap();
    assert_eq!(by(&f, &at("a")), "a");
    assert_eq!(by(&f, &at("b")), "ad+NEW");
    assert_eq!(f.born("daedalus-b.web"), born);
    assert_eq!(copies(&f), ["a"]);
    f.runner().go_back("b", true).unwrap();
    assert_eq!(f.0.borrow().disk.current, Some(two('a', 'a')));
    assert_eq!((by(&f, &at("b")), copies(&f)), ("a".into(), vec![]));
    sound(&f, "both back");
    assert!(f.runner().go_back("b", true).is_err());
}

#[test]
fn a_copy_is_reached_after_the_apps_were_off() {
    let f = runs_a();
    move_on(&f).unwrap();
    f.runner().off().unwrap();
    run(&f, &moved()).unwrap();
    f.runner().go_back("a", true).unwrap();
    assert_eq!(f.0.borrow().disk.current, Some(runs('a')));
    assert_eq!(by(&f, &at("a")), "a");
    sound(&f, "off and on");
}

/// A copy is of one version: an older or a newer one never gets it.
#[test]
fn a_version_that_keeps_the_data_goes_back_on_it_and_the_copy_to_its_own() {
    let same = |of: char, version: &str| {
        let digest = format!("sha256:{}", of.to_string().repeat(64));
        list_with(|a| {
            a.now.data = daedalus_pins::Data::Same;
            a.now.version = version.into();
            a.now.from = Some(format!("example.org/app:{version}"));
            a.now.builds.get_mut("linux-x64").unwrap().digest = digest;
        })
    };
    // Its data is as the one before can open it.
    let f = runs_a();
    let mut r = f.runner();
    r.tested = same('c', "3");
    r.update("a").unwrap();
    r.go_back("a", false).unwrap();
    assert_eq!(f.running()["daedalus-a.web"].0, image('a'));
    let why = r.go_back("a", false).unwrap_err();
    assert!(why.contains("nothing to go back to"), "{why}");
    // One with a copy, then one that needs none.
    let f = runs_a();
    move_on(&f).unwrap();
    let mut r = f.runner();
    r.tested = same('d', "4");
    r.update("a").unwrap();
    assert_eq!(copies(&f), ["a"]);
    assert!(f.0.borrow().images.contains(&image('a')), "the copy's own");
    r.go_back("a", false).unwrap();
    assert_eq!(f.running()["daedalus-a.web"].0, image('c'));
    assert!(by(&f, &at("a")).starts_with("acd"), "on what it keeps now");
    assert_eq!(copies(&f), ["a"]);
    r.go_back("a", true).unwrap();
    assert_eq!(f.running()["daedalus-a.web"].0, image('a'));
    assert_eq!(by(&f, &at("a")), "a");
}

#[test]
fn an_app_that_waits_is_not_updated() {
    let f = Fake::new();
    let films = |c: char| {
        let mut a = app("a", c);
        a["folders"]["films"] = json!({"kind": "library", "owner": "a"});
        let all = a["runs"]["web"]["mounts"].as_array_mut().unwrap();
        all.push(json!({"folder": "films", "target": "/films"}));
        plan(&[("a", a)])
    };
    let disk = |f: &Fake, there: bool| {
        let mut w = f.0.borrow_mut();
        w.disks.clear();
        if there {
            w.disks.insert("/mnt/usb".into(), "disk1".into());
        }
    };
    let films_at = "/mnt/usb/films";
    f.0.borrow_mut()
        .folders
        .insert(films_at.into(), "1:1".into());
    disk(&f, true);
    f.runner().place("a", "films", Some(films_at)).unwrap();
    run(&f, &films('a')).unwrap();
    disk(&f, false);
    let why = run(&f, &films('c')).unwrap_err();
    assert!(why.contains("Waiting for the disk") && why.ends_with("Nothing was started."));
    assert!(copies(&f).is_empty() && stages(&f).is_empty());
    // Gone in the middle: the new version never ran, so nothing is proven.
    disk(&f, true);
    f.0.borrow_mut().data.leaves = Some("/mnt/usb".into());
    let why = run(&f, &films('c')).unwrap_err();
    assert!(why.contains("not all back. Waiting for the disk"), "{why}");
    assert_eq!(f.0.borrow().disk.current, Some(films('a')));
    assert_eq!((by(&f, &at("a")), copies(&f)), ("a".into(), vec![]));
}

#[test]
fn nothing_is_said_to_run_that_does_not() {
    // The copy cannot be moved back.
    let f = runs_a();
    fails(&f);
    f.0.borrow_mut().data.stuck = Some(at("a"));
    let why = move_on(&f).unwrap_err();
    assert!(
        why.contains("a is not back yet. Daedalus is putting back"),
        "{why}"
    );
    assert!(!why.contains("runs again"), "{why}");
    let f = runs_a();
    fails(&f);
    f.0.borrow_mut().data.stuck = Some(at("a"));
    let why = run(&f, &moved()).unwrap_err();
    assert!(
        why.contains("not all back") && !why.contains("runs again"),
        "{why}"
    );
    // Nor on a person's way back.
    let f = runs_a();
    move_on(&f).unwrap();
    f.0.borrow_mut().data.stuck = Some(at("a"));
    let why = f.runner().go_back("a", true).unwrap_err();
    assert!(why.starts_with("a is not back yet."), "{why}");
    let waits = BTreeMap::from([("a".to_string(), "Waiting.".to_string())]);
    let said =
        |waits| crate::node::containers::change::done_or_waits("It runs.".into(), true, waits);
    assert_eq!(said(&waits), "Not all of it runs yet. a: Waiting.");
    assert_eq!(said(&BTreeMap::new()), "It runs.");
}

#[test]
fn no_old_version_starts_when_its_copy_is_not_there() {
    let f = runs_a();
    move_on(&f).unwrap();
    let ran = f.running();
    gone(&mut f.0.borrow_mut(), &format!("{}/.before", kept("a")));
    let why = f.runner().go_back("a", true).unwrap_err();
    assert!(why.contains("is not there any more"), "{why}");
    assert_eq!((f.running(), by(&f, &at("a"))), (ran, "ac".into()));
    assert!(f.0.borrow().data.spoiled.is_empty());
}

#[test]
fn half_a_copy_goes_before_the_record_needs_its_room() {
    let f = runs_a();
    f.0.borrow_mut().data.no_copy = true;
    f.0.borrow_mut().data.jam = true;
    let why = move_on(&f).unwrap_err();
    assert!(
        why.ends_with("What ran before runs again, with everything as it was."),
        "{why}"
    );
    holds_only(&f, &runs('a'), "full");
}

#[test]
fn a_disk_connected_in_what_it_keeps_is_not_copied() {
    let f = runs_a();
    let ran = f.running();
    let inside = format!("{}/photos", at("a"));
    f.0.borrow_mut().disks.insert(inside, "big".into());
    let why = move_on(&f).unwrap_err();
    assert!(why.contains("Disconnect it, and try again."), "{why}");
    assert_eq!((f.running(), copies(&f)), (ran, vec![]));
}

/// The agent from before copies reads the record while one is kept, and cannot
/// while one is made or put back: it would start an old version on new data.
#[test]
fn an_older_agent_reads_the_record_while_a_copy_is_kept() {
    let speaks = |s: &State| {
        serde_json::to_string(&s.apart().0)
            .unwrap()
            .contains("\"copies\"")
    };
    let f = runs_a();
    move_on(&f).unwrap();
    let kept = f.0.borrow().disk.clone();
    assert!(kept.copies.len() == 1 && !speaks(&kept));
    move_on(&f).unwrap_err();
    run(&f, &runs('e')).unwrap();
    f.runner().go_back("a", true).unwrap();
    let saves = std::mem::take(&mut f.0.borrow_mut().data.saves);
    let on_the_way = |s: &State| s.copies.iter().any(|c| c.stage != Stage::Kept);
    assert!(saves.iter().filter(|s| on_the_way(s)).count() > 6);
    for (was, now) in saves.iter().zip(&saves[1..]) {
        assert_eq!(speaks(now), on_the_way(now));
        // The power goes between the two files: it is as it was before both.
        let cut = was.apart().0.with(now.apart().1);
        let counts = |s: &State| -> BTreeMap<String, Stage> {
            let all = s.copies.iter().filter(|c| c.stage != Stage::Gone);
            all.map(|c| (c.id.clone(), c.stage)).collect()
        };
        assert_eq!(counts(&cut), counts(was));
    }
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    // The record cannot be written: the copies already are.
    std::fs::create_dir_all(dir.join("state.json")).unwrap();
    crate::node::containers::save_at(&dir, &kept).unwrap_err();
    assert!(dir.join("copies.json").exists());
    std::fs::remove_dir(dir.join("state.json")).unwrap();
    crate::node::containers::save_at(&dir, &kept).unwrap();
    assert_eq!(crate::node::containers::load(&dir), Ok(kept));
    // With nothing to say it is not there, and with no secret neither is theirs.
    crate::node::containers::save_at(&dir, &State::default()).unwrap();
    assert!(!dir.join("copies.json").exists());
    files::put_secret_at(&dir, "a", "key", "K=1").unwrap();
    files::put_secret_at(&dir, "b", "key", "K=1").unwrap();
    files::forget_secrets_at(&dir, "a").unwrap();
    assert!(dir.join("secrets/b/key.env").exists());
    files::forget_secrets_at(&dir, "b").unwrap();
    assert!(!dir.join("secrets").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_a_copy_takes_is_said_before_an_update() {
    let f = runs_a();
    let now = crate::node::containers::report(&mut with_list(&f), None);
    let said = now.copy_first("a").unwrap();
    assert!(said.contains("It may take 1.0 GB of free disk"), "{said}");
    move_on(&f).unwrap();
    let now = crate::node::containers::report(&mut with_list(&f), None);
    assert_eq!(now.copy_first("a"), None);
}
