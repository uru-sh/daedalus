//! The copy made before a version that may change what an app keeps
//! (copies.rs). The machine of maps knows here which versions wrote in each
//! folder, one letter each, and that an older one cannot open what a newer
//! one wrote.

use super::goes::order;
use super::versions::{list_with, move_on, moved, runs, with_list};
use super::*;
use crate::node::containers::copies::{until, TURNS_OVER};
use crate::node::containers::state::Stage;
use daedalus_plan::document::Kind;
use daedalus_plan::places;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Data {
    /// By folder: who wrote in it, the first one first.
    pub(super) by: BTreeMap<String, String>,
    /// What an older version did to what a newer one kept.
    pub(super) spoiled: Vec<String>,
    /// The copy the step now begun makes.
    pub(super) copying: Option<String>,
    /// The disk is full, or it copies at once.
    pub(super) no_copy: bool,
    at_once: bool,
    /// A folder that cannot be moved to.
    pub(super) stuck: Option<String>,
    /// The record cannot be written while half a copy is there.
    pub(super) jam: bool,
    /// Nor once a copy is so far; true: and nothing from then on.
    pub(super) jam_at: Option<(Stage, bool)>,
    pub(super) full: bool,
    /// A disk that goes while a copy is made.
    pub(super) leaves: Option<String>,
    /// Every record that was written.
    pub(super) saves: Vec<State>,
    /// How long the apps that say nothing still take.
    pub(super) wakes: Option<Duration>,
}

/// The record as its files have it. A copy is said to be back only once that is
/// on the disk.
pub(super) fn save(w: &mut World, state: &State) -> Result<(), String> {
    if let Some((at, stays)) = w.data.jam_at {
        if state.copies.iter().any(|c| c.stage == at) {
            (w.data.jam_at, w.data.full) = (None, stays);
            return Err(NO.into());
        }
    }
    if w.data.full {
        return Err(NO.into());
    }
    if w.data.jam && w.data.by.values().any(|by| by == "half") {
        return Err(NO.into());
    }
    let was = |id: &str| w.disk.copies.iter().find(|c| c.id == id).map(|c| c.stage);
    let mut all = state.copies.iter();
    if all.any(|c| c.stage == Stage::Gone && was(&c.id) == Some(Stage::Back)) {
        let last = |what: &str| w.did.iter().rposition(|c| c.starts_with(what));
        assert!(last("written") > last("unshare mv"), "not on the disk yet");
    }
    let (record, kept) = state.apart();
    w.disk = record.with(kept);
    w.data.saves.push(state.clone());
    Ok(())
}

pub(super) fn back(f: &Fake) {
    f.runner().go_back("a", true).unwrap();
}

pub(super) fn undo() -> Ask {
    let app = "a".into();
    Ask::Undo { app, copy: false }
}

const NO: &str = "exit 1: no space left on device";

fn mounts<'a>(b: &'a Held, path: &str) -> bool {
    let own = format!("source={path}");
    let inside = |a: &'a String| a.split(',').any(|p| p == own);
    b.args.iter().any(inside)
}

/// A container starts: it writes in each folder it has.
pub(super) fn wrote(w: &mut World, name: &str) {
    let b = &w.boxes[name];
    let version = b.image.chars().last().unwrap();
    let paths: Vec<_> = w.folders.keys().filter(|f| mounts(b, f)).collect();
    for path in paths {
        let by = w.data.by.entry(path.clone()).or_default();
        if by.chars().any(|c| c > version) {
            w.data.spoiled.push(format!("{name} in {path}: {by}"));
        }
        if !by.ends_with(version) {
            by.push(version);
        }
    }
}

pub(super) fn copying(args: &[String]) -> Option<String> {
    let copies = args.iter().any(|a| a == "--archive");
    copies.then(|| args.last().unwrap().clone())
}

/// The power went in the middle of a copy: some of it is there.
pub(super) fn cut(w: &mut World) {
    if let Some(to) = w.data.copying.take() {
        w.folders.insert(to.clone(), "0:0".into());
        w.data.by.insert(to, "half".into());
    }
}

pub(super) fn slept(w: &mut World, time: Duration) {
    if let Some(left) = w.data.wakes.take() {
        match left.checked_sub(time) {
            Some(left) => w.data.wakes = Some(left),
            None => w.mute.clear(),
        }
    }
}

/// A folder is removed, with all in it and what was written there.
pub(super) fn gone(w: &mut World, path: &str) {
    let inside = format!("{path}/");
    let folders = &mut w.folders;
    folders.retain(|f, _| f != path && !f.starts_with(&inside));
    w.data.by.retain(|path, _| folders.contains_key(path));
}

/// `from` and all in it, at `to`.
fn put(w: &mut World, from: &str, to: &str) {
    let moved = |p: &String| Some(format!("{to}{}", p.strip_prefix(from)?));
    let inside = |p: &String| p == from || p.starts_with(&format!("{from}/"));
    let all: Vec<_> = w.folders.iter().filter(|(p, _)| inside(p)).collect();
    let all: Vec<_> = all
        .iter()
        .map(|(p, o)| (moved(p).unwrap(), o.to_string()))
        .collect();
    w.folders.extend(all);
    if let Some(by) = w.data.by.get(from).cloned() {
        w.data.by.insert(to.into(), by);
    }
}

pub(super) fn podman(w: &mut World, a: &[&str]) -> Result<String, String> {
    match a {
        ["unshare", "find", path, "-mindepth", "1", "-xdev", "-delete"] => {
            if w.shut.contains(*path) {
                return Err("find: Permission denied".into());
            }
            w.data.by.insert(path.to_string(), String::new());
        }
        ["unshare", "mkdir", "-p", "-m", "700", "--", all @ ..] => {
            for path in all {
                w.folders.entry(path.to_string()).or_insert("0:0".into());
            }
        }
        ["unshare", "cp", "--", _, _] => {}
        ["unshare", "cp", "--reflink=always", "--", _, _] if w.data.at_once => {}
        ["unshare", "cp", "--reflink=always", "--", _, _] => return Err(NO.into()),
        ["unshare", "cp", "--archive", "--reflink=auto", "-T", "--", from, to] => {
            let on = |b: &Held| b.running && mounts(b, from);
            assert!(
                !w.boxes.values().any(on),
                "{from} is written while it is copied"
            );
            assert!(!w.folders.contains_key(*to), "a copy into another one");
            if let Some(disk) = w.data.leaves.take() {
                w.disks.remove(&disk);
            }
            if w.data.no_copy {
                w.data.copying = Some(to.to_string());
                cut(w);
                return Err(NO.into());
            }
            put(w, from, to);
        }
        ["unshare", "mv", "-T", "--", from, to] => {
            assert!(!w.boxes.values().any(|b| mounts(b, from) || mounts(b, to)));
            assert!(!w.folders.contains_key(*to), "{to} is in the way");
            if w.data.stuck.as_deref() == Some(to) {
                return Err("exit 1: input/output error".into());
            }
            put(w, from, to);
            let inside = format!("{from}/");
            w.folders
                .retain(|p, _| p != from && !p.starts_with(&inside));
            w.data.by.remove(*from);
        }
        _ => panic!("no such podman: {a:?}"),
    }
    Ok(String::new())
}

// ── what the tests ask ────────────────────────────────────────────────────

/// Where the folder `data` of an app is.
pub(super) fn at(app: &str) -> String {
    format!("{}/data", kept(app))
}

pub(super) fn kept(app: &str) -> String {
    places::home("/d", app, Kind::State)
}

pub(super) fn by(f: &Fake, path: &str) -> String {
    let w = f.0.borrow();
    assert!(w.folders.contains_key(path), "{path} is gone");
    w.data.by.get(path).cloned().unwrap_or_default()
}

/// The copies on the disk, each with who wrote it.
pub(super) fn copies(f: &Fake) -> Vec<String> {
    let w = f.0.borrow();
    let all = w.folders.keys().filter(|p| p.contains("/.before/"));
    let all = all.filter_map(|p| w.data.by.get(p).cloned());
    all.collect()
}

pub(super) fn stages(f: &Fake) -> Vec<Stage> {
    let w = f.0.borrow();
    w.disk.copies.iter().map(|c| c.stage).collect()
}

pub(super) fn runs_a() -> Fake {
    let f = Fake::new();
    run(&f, &runs('a')).unwrap();
    assert_eq!((by(&f, &at("a")), copies(&f)), ("a".into(), vec![]));
    f
}

pub(super) fn fails(f: &Fake) {
    f.0.borrow_mut().broken.insert(image('c'));
}

/// Whichever version runs has what it can open, and nothing half made is left.
pub(super) fn sound(f: &Fake, step: &str) {
    let w = f.0.borrow();
    assert!(w.data.spoiled.is_empty(), "{step}: {:?}", w.data.spoiled);
    let done = |c: &&crate::node::containers::state::Copied| c.stage != Stage::Kept;
    assert_eq!(w.disk.copies.iter().find(done), None, "{step}");
    let inside = |p: &&String| p.contains("/.before/");
    let of = |p: &&String| !w.disk.copies.iter().any(|c| p.contains(&c.id));
    let left: Vec<_> = w.folders.keys().filter(inside).filter(of).collect();
    assert!(left.is_empty(), "{step}: {left:?}");
}

#[test]
fn a_copy_is_made_before_the_new_version_and_kept_once_it_runs() {
    let f = runs_a();
    let closed = Rc::new(RefCell::new(Vec::new()));
    let mut r = with_list(&f);
    let seen = (closed.clone(), f.clone());
    r.close = Some(Box::new(move |apps| {
        assert!(!seen.1.running().is_empty(), "closed before it is stopped");
        seen.0.borrow_mut().extend(apps.iter().cloned());
    }));
    r.update("a").unwrap();
    assert_eq!(*closed.borrow(), ["a"]);
    assert_eq!(
        (by(&f, &at("a")), copies(&f)),
        ("ac".into(), vec!["a".into()])
    );
    // Nobody but the apps' user gets to it, and it has the owner it had.
    let w = f.0.borrow();
    let copy = &w.disk.copies[0];
    let own = format!("{}/.before", kept("a"));
    let made = format!(
        "unshare mkdir -p -m 700 -- {own} {own}/{0} {own}/{0}",
        copy.id
    );
    assert!(w.did.contains(&made), "{:?}", w.did);
    assert_eq!(w.folders[&format!("{own}/{}/data", copy.id)], "70:70");
    // It is on the disk before the new version starts.
    let when = |what: &str| w.did.iter().rposition(|c| c.starts_with(what)).unwrap();
    let flushed = w.did[..when("run ")].iter().rposition(|c| c == "written");
    assert!(flushed.unwrap() > when("unshare cp"));
    drop(w);
    let now = crate::node::containers::report(&mut r, None);
    assert_eq!(now.apps[0].copy.as_ref().unwrap().bytes, 1_000_000_000);
    sound(&f, "kept");
}

#[test]
fn a_version_that_does_not_start_leaves_the_one_before_with_what_it_kept() {
    let f = runs_a();
    fails(&f);
    let ran = f.running();
    let why = move_on(&f).unwrap_err();
    let start = "The new version did not start, so the one before runs again, with everything as it was: a stops";
    assert!(why.starts_with(start), "{why}");
    assert_eq!(f.running(), ran);
    assert_eq!((by(&f, &at("a")), copies(&f)), ("a".into(), vec![]));
    assert_eq!(f.0.borrow().folders[&at("a")], "70:70");
    sound(&f, "failed");
    f.0.borrow_mut().broken.clear();
    move_on(&f).unwrap();
    assert_eq!(by(&f, &at("a")), "ac");
    sound(&f, "again");
}

/// Before the copy, in it, after it, while the new version turns the data
/// over, and on the way back: at each step, the power goes.
#[test]
fn a_cut_at_any_step_leaves_a_version_and_what_it_can_open() {
    let whole = |f: &Fake, step: &str| {
        let current = f.0.borrow().disk.current.clone().unwrap();
        let kept = by(f, &at("a"));
        match current == moved() {
            true => assert!(kept == "ac" && copies(f) == ["a"], "{step}: {kept}"),
            false => assert!(kept == "a" && copies(f).is_empty(), "{step}: {kept}"),
        }
        holds_only(f, &current, step);
        sound(f, step);
    };
    cut_everywhere(&runs_a, &|f| move_on(f).unwrap(), &|f, step| {
        whole(f, step);
        // And it can be asked again.
        if f.0.borrow().disk.current != Some(moved()) {
            move_on(f).unwrap();
            whole(f, step);
        }
    });
    let bad = || {
        let f = runs_a();
        fails(&f);
        f
    };
    let went_back = |f: &Fake| drop(move_on(f).unwrap_err());
    cut_everywhere(&bad, &went_back, &|f, step| {
        assert_eq!(f.0.borrow().disk.current, Some(runs('a')), "{step}");
        whole(f, step);
    });
    // A second cut, on the way back from the first.
    let halfway = || {
        let f = runs_a();
        fails(&f);
        let mut r = with_list(&f);
        let next = r.updated("a").unwrap();
        r.check(&next).unwrap();
        let copy = r.copies_for(&next).unwrap();
        r.state.next = Some(next.clone());
        r.save().unwrap();
        r.copy(&copy).unwrap();
        r.up(&next, true).unwrap();
        assert_eq!(
            (by(&f, &at("a")), stages(&f)),
            ("ac".into(), vec![Stage::Trial])
        );
        boot(&f);
        f
    };
    let next_start = |f: &Fake| {
        let mut r = f.runner();
        r.recover().unwrap();
        r.keep().unwrap();
    };
    cut_everywhere(&halfway, &next_start, &whole);
    // A person's way back.
    let there = || {
        let f = runs_a();
        move_on(&f).unwrap();
        f
    };
    cut_everywhere(&there, &back, &whole);
    // Switched off in the middle of it: what is kept is the old version's.
    let off = |f: &Fake| f.runner().off().unwrap();
    cut_everywhere(&halfway, &off, &|f, step| {
        off(f);
        assert_eq!((by(f, &at("a")), copies(f)), ("a".into(), vec![]), "{step}");
    });
}

#[test]
fn a_copy_that_does_not_fit_is_said_and_nothing_is_touched() {
    let f = runs_a();
    let mut here = checks::Here::plenty();
    here.disk = Some(2_500_000_000);
    f.0.borrow_mut().here = Some(here);
    let (ran, born) = (f.running(), f.born("daedalus-a.web"));
    let why = move_on(&f).unwrap_err();
    assert_eq!(why, "The new version may change what a keeps, so a copy is made first. That takes 3.1 GB of free disk, and 2.5 GB is free. Make room, and try again. Nothing was started.");
    assert_eq!((f.running(), f.born("daedalus-a.web")), (ran, born));
    let brought = f.0.borrow().did.iter().any(|c| c.contains(&"c".repeat(64)));
    assert!(!brought, "nothing was downloaded");
    sound(&f, "no room");
    // A disk that copies at once needs none.
    f.0.borrow_mut().data.at_once = true;
    move_on(&f).unwrap();
    assert_eq!(
        (by(&f, &at("a")), copies(&f)),
        ("ac".into(), vec!["a".into()])
    );
    sound(&f, "at once");
}

#[test]
fn a_disk_that_fills_during_the_copy_leaves_the_version_that_ran() {
    let f = runs_a();
    f.0.borrow_mut().data.no_copy = true;
    let why = move_on(&f).unwrap_err();
    let start = "No copy of its data could be made, so it was not updated: exit 1: no space left";
    assert!(why.starts_with(start), "{why}");
    let new =
        f.0.borrow()
            .did
            .iter()
            .any(|c| c.starts_with("run ") && c.contains(&"c".repeat(64)));
    assert!(!new, "the new version never started");
    assert_eq!((by(&f, &at("a")), copies(&f)), ("a".into(), vec![]));
    holds_only(&f, &runs('a'), "full");
    sound(&f, "full");
}

/// An app of two parts, and another that uses a folder of it.
fn shared(c: char) -> Plan {
    let mut a = app("a", c);
    a["runs"]["db"] = json!({"image": image(c), "environment": {},
        "mounts": [{"folder": "rows", "target": "/rows"}]});
    a["folders"]["rows"] = json!({"kind": "state", "owner": "a", "user": 5});
    a["folders"]["films"] = json!({"kind": "library", "owner": "a"});
    a["folders"]["thumbs"] = json!({"kind": "cache", "owner": "a"});
    for folder in ["films", "thumbs"] {
        let all = a["runs"]["web"]["mounts"].as_array_mut().unwrap();
        all.push(json!({"folder": folder, "target": format!("/{folder}")}));
    }
    let mut b = app("b", 'a');
    b["folders"]["data"]["owner"] = json!("a");
    plan(&[("a", a), ("b", b), ("other", app("other", 'a'))])
}

#[test]
fn every_part_and_every_app_that_uses_its_folders_is_off_meanwhile() {
    let f = Fake::new();
    run(&f, &shared('b')).unwrap();
    let ran = f.running();
    let other = f.born("daedalus-other.web");
    f.0.borrow_mut().broken.insert(image('c'));
    run(&f, &shared('c')).unwrap_err();
    // `podman` above refuses to copy what somebody writes.
    let copied: Vec<_> = {
        let w = f.0.borrow();
        let all = w.did.iter().filter(|c| c.contains("cp --archive"));
        all.map(|c| c.split(' ').nth(6).unwrap().to_string())
            .collect()
    };
    assert_eq!(copied, [at("a"), format!("{}/rows", kept("a"))]);
    assert_eq!(f.running(), ran);
    assert_eq!(f.born("daedalus-other.web"), other, "it did not notice");
    assert_eq!(by(&f, &format!("{}/rows", kept("a"))), "b");
    // Written once, so it stays as it is; made again, so it begins empty.
    assert_eq!(by(&f, &format!("{}/films", kept("a"))), "bcb");
    assert_eq!(by(&f, "/d/cache/a/thumbs"), "b");
    // A folder the new version is the first to have does not stay half made.
    let mut more = shared('c');
    let a = more.apps.get_mut("a").unwrap();
    let new = json!({"kind": "state", "owner": "a"});
    a.folders
        .insert("new".into(), serde_json::from_value(new).unwrap());
    let new = json!({"folder": "new", "target": "/new"});
    let mounts = &mut a.runs.get_mut("db").unwrap().mounts;
    mounts.push(serde_json::from_value(new).unwrap());
    run(&f, &more).unwrap_err();
    let w = f.0.borrow();
    let new = format!("{}/new", kept("a"));
    assert!(!w.folders.contains_key(&new) && !w.disk.folders.contains_key(&new));
}

#[test]
fn no_copy_where_the_version_before_opens_what_it_keeps() {
    let same = list_with(|a| a.now.data = daedalus_pins::Data::Same);
    let f = runs_a();
    let mut r = f.runner();
    r.tested = same.clone();
    r.update("a").unwrap();
    assert!(copies(&f).is_empty() && stages(&f).is_empty());
    // Unless it is older than any the list speaks of.
    let f = runs_a();
    let far = list_with(|a| {
        a.now.data = daedalus_pins::Data::Same;
        a.now.comes_from = Some("2".into());
    });
    r = f.runner();
    r.tested = far;
    run_with(&mut r, &moved()).unwrap();
    assert_eq!(copies(&f), ["a"]);
    // Another setting is no other version, nor is it one that left and is back.
    let f = runs_a();
    let mut a = app("a", 'a');
    a["runs"]["web"]["environment"]["NEW"] = json!("1");
    run(&f, &plan(&[("a", a)])).unwrap();
    run(&f, &plan(&[])).unwrap();
    run(&f, &runs('a')).unwrap();
    f.runner().off().unwrap();
    run(&f, &runs('a')).unwrap();
    f.runner().remove_app("a", false).unwrap();
    run(&f, &runs('a')).unwrap();
    assert!(!f.0.borrow().did.iter().any(|c| c.contains("cp ")));
    // One that comes back newer is.
    run(&f, &plan(&[])).unwrap();
    run(&f, &moved()).unwrap();
    assert_eq!(
        (by(&f, &at("a")), copies(&f)),
        ("ac".into(), vec!["a".into()])
    );
}

fn run_with(r: &mut Containers<Fake>, p: &Plan) -> Result<(), String> {
    r.check(p)?;
    r.apply()
}

#[test]
fn a_folder_a_person_picked_is_never_put_at_risk() {
    let f = Fake::new();
    f.0.borrow_mut()
        .folders
        .insert("/mnt/mine".into(), "1:1".into());
    f.runner().place("a", "data", Some("/mnt/mine")).unwrap();
    // A first start is no update.
    run(&f, &runs('a')).unwrap();
    let ran = f.running();
    let now = crate::node::containers::report(&mut with_list(&f), None);
    let waits = now.apps[0].newer.clone().unwrap().waits.unwrap();
    assert!(waits.contains("/mnt/mine. That folder is yours"), "{waits}");
    let why = move_on(&f).unwrap_err();
    assert!(why.starts_with(&waits), "{why}");
    assert_eq!((f.running(), by(&f, "/mnt/mine")), (ran, "a".into()));
}

#[test]
fn what_people_saved_after_it_came_up_is_never_thrown_away_by_itself() {
    let f = runs_a();
    move_on(&f).unwrap();
    f.0.borrow_mut().data.by.insert(at("a"), "ac+NEW".into());
    // It stops for good an hour later: what is there is there.
    fails(&f);
    f.0.borrow_mut()
        .boxes
        .get_mut("daedalus-a.web")
        .unwrap()
        .running = false;
    for _ in 0..3 {
        let mut r = f.runner();
        r.recover().unwrap();
        r.keep().unwrap();
    }
    assert!(by(&f, &at("a")).starts_with("ac+NEW"));
    // Going back is a person's, who is told the price first.
    let said = f.runner().go_back("a", false).unwrap_err();
    assert!(
        said.contains("what was saved in it since then is lost"),
        "{said}"
    );
    assert!(by(&f, &at("a")).starts_with("ac+NEW"));
    f.runner().go_back("a", true).unwrap();
    assert_eq!((by(&f, &at("a")), copies(&f)), ("a".into(), vec![]));
    assert_eq!(f.0.borrow().disk.current, Some(runs('a')));
    sound(&f, "back");
}

#[test]
fn without_a_copy_nothing_goes_back_to_a_version_that_cannot_open_it() {
    let f = runs_a();
    move_on(&f).unwrap();
    let ran = f.running();
    let days = |f: &Fake, days: u64| {
        let ago = crate::time::rfc3339_ago(days * 24 * 60 * 60);
        f.0.borrow_mut().disk.copies[0].at = ago;
        f.runner().keep().unwrap();
    };
    days(&f, 6);
    assert_eq!(copies(&f), ["a"]);
    // A week later it is gone.
    days(&f, 8);
    assert!(copies(&f).is_empty() && stages(&f).is_empty());
    for copy in [false, true] {
        let why = f.runner().go_back("a", copy).unwrap_err();
        assert!(why.contains("There is no copy"), "{why}");
    }
    assert_eq!((f.running(), by(&f, &at("a"))), (ran, "ac".into()));
}

#[test]
fn the_next_update_replaces_the_copy_once_it_runs() {
    let f = runs_a();
    move_on(&f).unwrap();
    let e = runs('e');
    f.0.borrow_mut().broken.insert(image('e'));
    run(&f, &e).unwrap_err();
    assert_eq!(copies(&f), ["a"], "the one there was is not lost for it");
    f.0.borrow_mut().broken.clear();
    run(&f, &e).unwrap();
    assert_eq!(
        (by(&f, &at("a")), copies(&f)),
        ("ace".into(), vec!["ac".into()])
    );
    // It goes with the app's data, and stays without that word.
    f.runner().remove_app("a", false).unwrap();
    assert_eq!(copies(&f), ["ac"]);
    f.runner().remove_app("a", true).unwrap();
    assert!(copies(&f).is_empty() && stages(&f).is_empty());
}

#[test]
fn an_app_whose_copy_is_not_back_waits_and_the_others_run() {
    let f = Fake::new();
    let both = |c: char| plan(&[("a", app("a", c)), ("b", app("b", 'a'))]);
    run(&f, &both('a')).unwrap();
    fails(&f);
    f.0.borrow_mut().data.stuck = Some(at("a"));
    run(&f, &both('c')).unwrap_err();
    for _ in 0..2 {
        let mut r = f.runner();
        r.recover().unwrap();
        r.keep().unwrap();
        assert!(r.waiting["a"].contains("putting back what it kept"));
        assert_eq!(f.running().keys().collect::<Vec<_>>(), ["daedalus-b.web"]);
        // Never an empty folder in its place, and no other version either.
        assert!(!f.0.borrow().folders.contains_key(&at("a")));
        assert!(run(&f, &both('d')).is_err());
    }
    f.0.borrow_mut().data.stuck = None;
    f.runner().keep().unwrap();
    assert_eq!((by(&f, &at("a")), f.running().len()), ("a".into(), 2));
    sound(&f, "back at last");
}

#[test]
fn a_version_that_turns_its_data_over_for_minutes_is_waited_for() {
    let f = runs_a();
    let takes = |f: &Fake, time: Duration| {
        let mut w = f.0.borrow_mut();
        w.mute.insert(image('c'));
        w.data.wakes = Some(time);
    };
    takes(&f, TURNS_OVER * 2);
    assert!(move_on(&f)
        .unwrap_err()
        .contains("with everything as it was"));
    assert_eq!(by(&f, &at("a")), "a");
    f.0.borrow_mut().mute.clear();
    takes(&f, TURNS_OVER - Duration::from_secs(60));
    move_on(&f).unwrap();
    // Without a copy to go back to, nothing is turned over.
    let f = runs_a();
    let mut r = f.runner();
    r.tested = list_with(|a| a.now.data = daedalus_pins::Data::Same);
    takes(&f, Duration::from_secs(600));
    assert!(r.update("a").is_err());
}

#[test]
fn an_order_of_the_home_makes_a_copy_first_too() {
    let f = Fake::new();
    let carry = |f: &Fake, put: Plan| with_list(f).carry(&order(put, &[], &[]));
    carry(&f, runs('a')).unwrap();
    fails(&f);
    let why = carry(&f, moved()).unwrap_err();
    assert!(why.ends_with("What ran before runs again, with everything as it was."));
    assert_eq!(by(&f, &at("a")), "a");
    f.0.borrow_mut().broken.clear();
    carry(&f, moved()).unwrap();
    assert_eq!(copies(&f), ["a"]);
    let w = f.0.borrow();
    assert!(until(&w.disk.copies[0]) > w.disk.copies[0].at);
}
