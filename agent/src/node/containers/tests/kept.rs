//! What a copy promises when a folder, a copy or the record is not where it
//! was: no old version ever starts on what a newer one left (copies.rs).

use super::copies::*;
use super::goes::order;
use super::versions::{list_with, move_on, moved, runs, with_list};
use super::*;
use crate::node::containers::state::Stage;
use crate::node::containers::{load, report, save_at};

fn updated() -> Fake {
    let f = runs_a();
    move_on(&f).unwrap();
    f
}

/// As the loop does at each look.
fn look(f: &Fake) -> Containers<Fake> {
    let mut r = f.runner();
    r.recover().unwrap();
    r.keep().unwrap();
    r
}

fn a_runs(f: &Fake) -> Option<char> {
    let all = f.running();
    all.get("daedalus-a.web")?.0.chars().last()
}

fn unspoiled(f: &Fake) {
    assert_eq!(f.0.borrow().data.spoiled, Vec::<String>::new());
}

/// Its data on another disk, moved there by a person.
fn elsewhere(f: &Fake) {
    let mut w = f.0.borrow_mut();
    w.folders.insert("/mnt/big".into(), "1:1".into());
    w.data.by.insert("/mnt/big".into(), "ac".into());
}

#[test]
fn a_copy_does_not_come_back_to_a_folder_the_app_left() {
    let f = updated();
    elsewhere(&f);
    f.runner().place("a", "data", Some("/mnt/big")).unwrap();
    let why = f.runner().go_back("a", true).unwrap_err();
    assert!(why.contains("in /mnt/big now"), "{why}");
    assert_eq!((a_runs(&f), copies(&f)), (Some('c'), vec!["a".into()]));
    unspoiled(&f);
    // In its old place again, it goes back.
    f.runner().place("a", "data", None).unwrap();
    back(&f);
    assert_eq!((a_runs(&f), by(&f, &at("a"))), (Some('a'), "a".into()));
    // Nor does the folder move while its copy is on the way back.
    let f = updated();
    elsewhere(&f);
    f.0.borrow_mut().data.stuck = Some(at("a"));
    f.runner().go_back("a", true).unwrap_err();
    let why = f.runner().place("a", "data", Some("/mnt/big")).unwrap_err();
    assert!(why.contains("on its way back"), "{why}");
    f.0.borrow_mut().data.stuck = None;
    look(&f);
    assert_eq!((a_runs(&f), by(&f, &at("a"))), (Some('a'), "a".into()));
    unspoiled(&f);
}

#[test]
fn a_folder_that_was_state_is_copied_whatever_the_new_version_calls_it() {
    let mut new = app("a", 'c');
    new["folders"]["data"]["kind"] = json!("library");
    let new = plan(&[("a", new)]);
    let f = runs_a();
    fails(&f);
    run(&f, &new).unwrap_err();
    assert_eq!((a_runs(&f), by(&f, &at("a"))), (Some('a'), "a".into()));
    f.0.borrow_mut().broken.clear();
    run(&f, &new).unwrap();
    assert_eq!(copies(&f), ["a"]);
    back(&f);
    assert_eq!((a_runs(&f), by(&f, &at("a"))), (Some('a'), "a".into()));
    unspoiled(&f);
}

/// `b` keeps what it has in the folder of `a`, or only reads there.
fn lends(b: char, read_only: bool) -> Plan {
    let mut two = app("b", b);
    two["folders"]["data"]["owner"] = json!("a");
    two["runs"]["web"]["mounts"][0]["readOnly"] = json!(read_only);
    plan(&[("a", app("a", 'a')), ("b", two)])
}

#[test]
fn an_app_that_writes_in_what_another_keeps_is_not_updated() {
    let f = Fake::new();
    run(&f, &lends('a', false)).unwrap();
    let ran = f.running();
    let why = run(&f, &lends('c', false)).unwrap_err();
    assert!(why.contains("b writes in too") && why.ends_with("Nothing was started."));
    assert_eq!((f.running(), copies(&f)), (ran, vec![]));
    // One that did all the same does not go back.
    {
        let mut w = f.0.borrow_mut();
        w.disk.previous = Some(lends('a', false));
        w.disk.current = Some(lends('c', false));
    }
    look(&f);
    let why = f.runner().go_back("b", false).unwrap_err();
    assert!(why.contains("There is no copy from before"), "{why}");
    // One that only reads there is.
    let f = Fake::new();
    run(&f, &lends('a', true)).unwrap();
    run(&f, &lends('c', true)).unwrap();
}

#[test]
fn a_copy_that_goes_on_its_way_back_is_missed() {
    let f = updated();
    let own = format!("{}/.before", kept("a"));
    let id = f.0.borrow().disk.copies[0].id.clone();
    // The first of its two moves does not come, and somebody makes room.
    f.0.borrow_mut().data.stuck = Some(format!("{own}/{id}/data~"));
    let why = f.runner().go_back("a", true).unwrap_err();
    assert!(why.starts_with("a is not back yet."), "{why}");
    gone(&mut f.0.borrow_mut(), &own);
    f.0.borrow_mut().data.stuck = None;
    for _ in 0..2 {
        let r = look(&f);
        let why = &r.waiting["a"];
        assert!(why.contains("is not there any more"), "{why}");
        assert_eq!((a_runs(&f), by(&f, &at("a"))), (None, "ac".into()));
    }
    unspoiled(&f);
}

#[test]
fn a_new_version_that_cannot_be_written_down_is_taken_back_at_once() {
    // For a moment.
    let f = runs_a();
    f.0.borrow_mut().data.jam_at = Some((Stage::Kept, false));
    let why = move_on(&f).unwrap_err();
    let start = "The new version ran, but that could not be written down, so the one before runs again, with everything as it was: ";
    assert!(why.starts_with(start), "{why}");
    let whole = |f: &Fake| {
        assert_eq!((a_runs(f), by(f, &at("a"))), (Some('a'), "a".into()));
        assert_eq!(f.0.borrow().disk.current, Some(runs('a')));
        sound(f, "taken back");
    };
    whole(&f);
    // And for longer: nobody saves anything in it that would be lost.
    let f = runs_a();
    f.0.borrow_mut().data.jam_at = Some((Stage::Kept, true));
    let mut r = with_list(&f);
    let why = r.update("a").unwrap_err();
    assert!(why.contains("a is not back yet"), "{why}");
    assert_eq!(a_runs(&f), None);
    assert!(r.recover().is_err());
    assert_eq!(a_runs(&f), None);
    f.0.borrow_mut().data.full = false;
    // With the power gone in between, or not.
    boot(&f);
    look(&f);
    whole(&f);
}

#[test]
fn what_cannot_be_written_down_is_not_begun() {
    for copy in [true, false] {
        let f = updated();
        let ran = f.running();
        let mut r = f.runner();
        f.0.borrow_mut().data.full = true;
        match copy {
            true => assert!(r.go_back("a", true).unwrap_err().contains("stays as it is")),
            false => assert!(run_e(&mut r).ends_with("Nothing was started.")),
        }
        f.0.borrow_mut().data.full = false;
        assert!(!r.recover().unwrap(), "nothing was interrupted");
        r.keep().unwrap();
        assert_eq!((f.running(), copies(&f)), (ran, vec!["a".into()]));
    }
}

fn run_e(r: &mut Containers<Fake>) -> String {
    f_images(r);
    r.check(&runs('e')).and_then(|_| r.apply()).unwrap_err()
}

/// Its image is here, so nothing is written before the change itself.
fn f_images(r: &mut Containers<Fake>) {
    r.m.0.borrow_mut().images.insert(image('e'));
}

/// `f`, read again from files with a damaged `copies.json`.
fn damaged(f: &Fake, text: &[u8], act: impl FnOnce(&std::path::Path, Containers<Fake>)) {
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    save_at(&dir, &f.0.borrow().disk).unwrap();
    std::fs::write(dir.join("copies.json"), text).unwrap();
    act(&dir, Containers::new(f.clone(), load(&dir).unwrap()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn copies_nobody_can_read_of_stop_no_app() {
    for text in [&b""[..], b"{\"copies\": [{"] {
        let f = Fake::new();
        let both = |a: char| plan(&[("a", app("a", a)), ("b", app("b", 'd'))]);
        run(&f, &both('a')).unwrap();
        run(&f, &both('c')).unwrap();
        // One more change: what the copy is of is in no plan any more.
        let mut more = both('c');
        let env = &mut more
            .apps
            .get_mut("b")
            .unwrap()
            .runs
            .get_mut("web")
            .unwrap()
            .environment;
        env.insert("NEW".into(), serde_json::from_value(json!("1")).unwrap());
        run(&f, &more).unwrap();
        boot(&f);
        damaged(&f, text, |dir, mut r| {
            r.recover().unwrap();
            r.keep().unwrap();
            assert_eq!(f.running().len(), 2);
            let now = report(&mut r, None);
            let said = now
                .notes
                .iter()
                .any(|n| n.contains("copies.json) cannot be read"));
            assert!(said, "{:?}", now.notes);
            // What needs a copy waits.
            let no = |why: Result<(), String>| {
                let why = why.unwrap_err();
                assert!(why.contains("copies.json) cannot be read"), "{why}");
            };
            no(r.go_back("a", true));
            no(r.go_back("a", false));
            no(r.check(&both('e')).and_then(|_| r.apply()));
            assert_eq!((a_runs(&f), copies(&f)), (Some('c'), vec!["a".into()]));
            assert!(f.0.borrow().images.contains(&image('a')), "the copy's own");
            // What does not, does not; and nothing is written over the file.
            r.remove_app("b", false).unwrap();
            save_at(dir, &r.state).unwrap();
            assert_eq!(std::fs::read(dir.join("copies.json")).unwrap(), text);
            // What was learnt meanwhile is not lost with it.
            assert!(load(dir).unwrap().moved.contains_key("b"));
            // An app that left may have been newer than what comes back.
            r.state.moved.clear();
            r.state.previous = Some(both('a'));
            no(r.go_back("b", false));
            // Deleted, the copies are forgotten and all is as it was.
            std::fs::remove_file(dir.join("copies.json")).unwrap();
            assert_eq!(load(dir).unwrap().unread, None);
        });
    }
}

/// The record as agent 0.50.0 reads it.
#[allow(dead_code)]
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Old {
    current: Option<Value>,
    previous: Option<Value>,
    next: Option<Value>,
    folders: Value,
    ports: Value,
    images: Value,
    last: Option<Value>,
}

#[test]
fn agent_0_50_0_reads_the_record_after_apps_left() {
    let f = updated();
    let reads = |f: &Fake| {
        let dir = std::env::temp_dir().join(crate::util::mint_id());
        save_at(&dir, &f.0.borrow().disk).unwrap();
        let old = std::fs::read(dir.join("state.json")).unwrap();
        serde_json::from_slice::<Old>(&old).unwrap();
        assert_eq!(load(&dir).unwrap(), f.0.borrow().disk);
        std::fs::remove_dir_all(dir).unwrap();
    };
    reads(&f);
    f.runner().off().unwrap();
    assert!(f.0.borrow().disk.moved.contains_key("a"));
    reads(&f);
    run(&f, &moved()).unwrap();
    f.runner().remove_app("a", false).unwrap();
    reads(&f);
    // And one that has it still, from a newer one, is read here.
    let text = serde_json::to_string(&f.0.borrow().disk).unwrap();
    assert!(text.contains("\"moved\""));
    assert_eq!(
        serde_json::from_str::<State>(&text).unwrap(),
        f.0.borrow().disk
    );
}

#[test]
fn what_is_said_of_a_copy_is_true() {
    let newer = |version: &str, of: char| {
        let digest = format!("sha256:{}", of.to_string().repeat(64));
        list_with(|a| {
            a.now.data = daedalus_pins::Data::Same;
            a.now.version = version.into();
            a.now.from = Some(format!("example.org/app:{version}"));
            a.now.builds.get_mut("linux-x64").unwrap().digest = digest;
        })
    };
    // The version it is of, not that of the last update.
    let tagged = |c: char, tag: &str| {
        let mut a = app("a", c);
        a["runs"]["web"]["image"] = json!(image(c).replace("app@", &format!("app:{tag}@")));
        plan(&[("a", a)])
    };
    let f = Fake::new();
    run(&f, &tagged('a', "2")).unwrap();
    move_on(&f).unwrap();
    let mut r = f.runner();
    r.tested = newer("4", 'd');
    r.update("a").unwrap();
    let now = report(&mut r, None);
    assert_eq!(now.apps[0].version.as_deref(), Some("4"));
    let copy = now.apps[0].copy.as_ref().unwrap();
    assert_eq!(copy.version.as_deref(), Some("2"));
    // Of an app that is off.
    r.remove_app("a", false).unwrap();
    let why = r.go_back("a", true).unwrap_err();
    assert!(why.starts_with("a is off this computer.") && why.contains("of version 2 is kept"));
    // The old one does not start either.
    let f = updated();
    f.0.borrow_mut().broken.insert(image('a'));
    let why = f.runner().go_back("a", true).unwrap_err();
    assert!(
        why.contains("what was saved in it since then is gone"),
        "{why}"
    );
    assert!(!why.contains("apps."), "{why}");
}

#[test]
fn what_is_done_after_a_cut_is_not_called_interrupted() {
    let asked = |f: &Fake| {
        f.0.borrow_mut().disk.last = Some(ContainersLast {
            id: 1,
            ok: false,
            said: "cut".into(),
            app: None,
            waits: false,
        });
    };
    let start = || {
        let f = updated();
        asked(&f);
        f
    };
    let whole = |f: &Fake, step: &str| {
        let w = f.0.borrow();
        let last = w.disk.last.as_ref().unwrap();
        let done = w.disk.current == Some(runs('a'));
        assert_eq!((last.ok, last.said != "cut"), (done, done), "{step}");
    };
    cut_everywhere(&start, &|f| back(f), &whole);
}

#[test]
fn a_refused_way_back_changes_nothing() {
    let f = updated();
    let mut r = f.runner();
    for c in &mut r.state.copies {
        let was = c.was.as_mut().unwrap();
        was.folders.get_mut("data").unwrap().owner = "nobody".into();
    }
    let before = r.state.clone();
    r.go_back("a", true).unwrap_err();
    assert_eq!(r.state, before);
}

/// The power goes while an old copy is removed, and the clock starts in the
/// past: half of it is not offered.
#[test]
fn an_old_copy_is_written_off_before_it_goes() {
    let f = updated();
    f.0.borrow_mut().disk.copies[0].at = crate::time::rfc3339_ago(8 * 24 * 60 * 60);
    f.0.borrow_mut().data.saves.clear();
    let did = f.0.borrow().did.len();
    f.runner().tidy();
    let w = f.0.borrow();
    assert!(w.did[did..].iter().any(|c| c.contains("rm -rf")));
    assert_eq!(w.data.saves[0].copies[0].stage, Stage::Gone);
}

/// Two apps, each of two parts, updated at once and taken back one by one; the
/// power goes at any step.
#[test]
fn two_apps_of_two_parts_go_back_one_by_one() {
    let one = |id: &str, c: char| {
        let mut a = app(id, c);
        a["runs"]["db"] = json!({"image": image(c), "environment": {},
            "mounts": [{"folder": "rows", "target": "/rows"}]});
        a["folders"]["rows"] = json!({"kind": "state", "owner": id, "user": 5});
        a
    };
    let both = |a: char, b: char| plan(&[("a", one("a", a)), ("b", one("b", b))]);
    let start = || {
        let f = Fake::new();
        run(&f, &both('a', 'a')).unwrap();
        f
    };
    let whole = |f: &Fake, step: &str| {
        let now = f.0.borrow().disk.current.clone().unwrap();
        holds_only(f, &now, step);
        sound(f, step);
        for id in ["a", "b"] {
            let old = now.apps[id].runs["web"].image.ends_with('a');
            let want = if old { "a" } else { "ac" };
            for path in [at(id), format!("{}/rows", kept(id))] {
                assert_eq!(by(f, &path), want, "{step} {path}");
            }
        }
    };
    cut_everywhere(&start, &|f| run(f, &both('c', 'c')).unwrap(), &whole);
    let updated = || {
        let f = start();
        run(&f, &both('c', 'c')).unwrap();
        f
    };
    cut_everywhere(&updated, &|f| back(f), &|f, step| {
        whole(f, step);
        let now = f.0.borrow().disk.current.clone().unwrap();
        assert_eq!(now.apps["b"], both('c', 'c').apps["b"], "{step}");
        assert!(f.runner().copy_of("b").is_some(), "{step}");
    });
    let half = || {
        let f = updated();
        back(&f);
        f
    };
    let second = |f: &Fake| f.runner().go_back("b", true).unwrap();
    cut_everywhere(&half, &second, &whole);
}

/// Nothing was there for it to replace, and the power goes at any step.
#[test]
fn a_copy_comes_back_where_there_is_nothing_left() {
    let empty = || {
        let f = updated();
        gone(&mut f.0.borrow_mut(), &at("a"));
        f
    };
    cut_everywhere(&empty, &|f| back(f), &|f, step| {
        let w = f.0.borrow();
        assert!(w.data.spoiled.is_empty(), "{step}");
        if w.disk.current == Some(runs('a')) {
            drop(w);
            assert_eq!(
                (a_runs(f), by(f, &at("a"))),
                (Some('a'), "a".into()),
                "{step}"
            );
        }
    });
}

#[test]
fn a_copy_in_its_place_is_known_there_when_that_could_not_be_written_down() {
    let f = updated();
    f.0.borrow_mut().data.jam_at = Some((Stage::Gone, true));
    let mut r = f.runner();
    let why = r.go_back("a", true).unwrap_err();
    assert!(why.starts_with("a is not back yet."), "{why}");
    assert!(r.recover().is_err());
    f.0.borrow_mut().data.full = false;
    boot(&f);
    look(&f);
    assert_eq!((a_runs(&f), by(&f, &at("a"))), (Some('a'), "a".into()));
    sound(&f, "known");
}

// ── data on a disk its owner picked ───────────────────────────────────────

fn mine(f: &Fake) {
    f.0.borrow_mut()
        .folders
        .insert("/mnt/mine".into(), "1:1".into());
    f.runner().place("a", "data", Some("/mnt/mine")).unwrap();
}

/// Taken off, and ordered again in a version that cannot go back: refused,
/// since no copy can be put back in a folder that is a person's.
fn comes_back_no_newer(f: &Fake) {
    f.runner().remove_app("a", false).unwrap();
    let was = by(f, "/mnt/mine");
    let said = with_list(f).carry(&order(moved(), &[], &[])).unwrap_err();
    assert!(said.contains("That folder is yours"), "{said}");
    assert_eq!((a_runs(f), by(f, "/mnt/mine")), (None, was));
    unspoiled(f);
}

#[test]
fn an_app_placed_before_its_first_start_comes_back_no_newer() {
    let f = Fake::new();
    mine(&f);
    run(&f, &runs('a')).unwrap();
    comes_back_no_newer(&f);
}

#[test]
fn an_app_placed_later_comes_back_no_newer() {
    let f = runs_a();
    mine(&f);
    f.0.borrow_mut()
        .data
        .by
        .insert("/mnt/mine".into(), "a".into());
    f.runner().keep().unwrap();
    comes_back_no_newer(&f);
}

/// What a person's own disk keeps is opened with that key: it stays, though
/// no folder made here tells that the app ever ran.
#[test]
fn a_start_that_fails_leaves_the_key_of_an_app_that_ran_before() {
    let f = Fake::new();
    mine(&f);
    run(&f, &plan(&[("a", locked("a", 'a'))])).unwrap();
    f.runner().remove_app("a", false).unwrap();
    let mut c = order(plan(&[("a", locked("a", 'a'))]), &[], &[]);
    c.fresh.insert("a".into());
    let before = f.0.borrow().secrets.clone();
    f.0.borrow_mut().broken.insert(image('a'));
    f.runner().carry(&c).unwrap_err();
    assert!(f.0.borrow().secrets == before, "its key is gone");
}

/// A no to what a part is for: the part goes and the app runs on. What the part
/// kept is where it was, and a yes finds it there.
#[test]
fn a_part_that_is_switched_off_leaves_its_folder() {
    let f = Fake::new();
    let yes = parts_plan(&[("a", parts('1', 'c', 'd'))]);
    let mut no = parts('1', 'c', 'd');
    no["runs"].as_object_mut().unwrap().remove("database");
    no["runs"]["a"]["dependsOn"] = json!(["cache"]);
    let no = parts_plan(&[("a", no)]);
    run(&f, &yes).unwrap();
    let data = |f: &Fake| {
        let all = f.0.borrow().folders.clone();
        all.into_iter().find(|(at, _)| at.ends_with("/a/data"))
    };

    let kept = data(&f);
    assert!(kept.is_some());
    run(&f, &no).unwrap();
    let runs = f.running();
    assert!(runs.contains_key(PARTS[0]) && !f.0.borrow().boxes.contains_key(PARTS[2]));
    assert_eq!(data(&f), kept);
    run(&f, &yes).unwrap();
    assert!(f.running().contains_key(PARTS[2]));
    assert_eq!(data(&f), kept);
}
