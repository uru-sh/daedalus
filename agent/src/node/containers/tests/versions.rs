//! What the list of tested versions does with the apps that run.

use super::goes::order;
use super::room::pulled;
use super::*;
use crate::node::containers::tested::Tested;
use daedalus_pins::List;
use std::sync::Arc;

/// Three versions of an app's image; the last is the newest a server proved.
/// `parts` has a database that stayed as it was, and nothing on arm64.
const LIST: &str = r#"{"format": 1, "made": "2026-05-03T10:00:00Z", "until": "2026-08-01", "things": {
  "a": {"version": "3", "from": "example.org/app:3", "builds":
        {"linux-x64": {"digest": "sha256:C", "size": 9}, "linux-arm64": {"digest": "sha256:8", "size": 8}}},
  "parts": {"version": "6", "from": "example.org/page:6", "builds":
        {"linux-x64": {"digest": "sha256:E", "size": 9}}},
  "parts-database": {"version": "18", "from": "docker.io/library/postgres:18", "builds":
        {"linux-x64": {"digest": "sha256:F", "size": 9}, "linux-arm64": {"digest": "sha256:7", "size": 9}}},
  "other-database": {"version": "19", "from": "docker.io/library/postgres:19", "builds":
        {"linux-x64": {"digest": "sha256:9", "size": 9}, "linux-arm64": {"digest": "sha256:6", "size": 9}}}}}"#;

fn list() -> Arc<List> {
    let mut text = LIST.to_string();
    for c in ["C", "E", "F", "9", "8", "7", "6"] {
        let digest = c.to_lowercase().repeat(64);
        text = text.replace(&format!("sha256:{c}\""), &format!("sha256:{digest}\""));
    }
    Arc::new(List::read(text.as_bytes()).unwrap())
}

/// `list` with something else said of the newest version of `a`.
pub(super) fn list_with(change: impl FnOnce(&mut daedalus_pins::Thing)) -> Arc<List> {
    let mut list = List::clone(&list());
    change(list.things.get_mut("a").unwrap());
    Arc::new(list)
}

pub(super) fn with_list(f: &Fake) -> Containers<Fake> {
    let mut r = f.runner();
    r.tested = list();
    r
}

pub(super) fn move_on(f: &Fake) -> Result<(), String> {
    with_list(f).update("a")
}

pub(super) fn runs(c: char) -> Plan {
    plan(&[("a", app("a", c))])
}

/// `runs`, as a computer that moved on has it: with the list's own tag.
pub(super) fn moved() -> Plan {
    let mut a = app("a", 'c');
    a["runs"]["web"]["image"] = json!(image('c').replace("app@", "app:3@"));
    plan(&[("a", a)])
}

/// A version a home chose itself, of a tag that is no number.
fn chosen() -> Plan {
    let mut a = app("a", 'f');
    a["runs"]["web"]["image"] = json!(image('f').replace("app@", "app:mine@"));
    plan(&[("a", a)])
}

/// The list this agent ships, carried out: what podman is asked for is the
/// fingerprint, so a tag that moved since changes nothing.
#[test]
fn an_app_is_brought_by_its_fingerprint_and_never_by_its_tag() {
    let list = crate::node::tested::list();
    let mut all = list.things.values().map(|t| &t.now);
    let shipped = all.find(|r| r.builds.contains_key("linux-x64")).unwrap();
    let image = shipped.image("linux-x64").unwrap();
    let mut a = app("a", 'a');
    a["runs"]["web"]["image"] = json!(image);
    let p = plan(&[("a", a)]);
    let f = Fake::new();
    run(&f, &p).unwrap();
    let tagged = shipped.from.as_deref().unwrap();
    let exact = image.replace(&tagged[tagged.rfind(':').unwrap()..], "");
    let pulls = |f: &Fake| {
        let w = f.0.borrow();
        let all = w.did.iter().filter(|c| c.starts_with("pull"));
        all.cloned().collect::<Vec<_>>()
    };
    assert_eq!(pulls(&f), [format!("pull --quiet {exact}")]);
    assert!(!f.0.borrow().did.iter().any(|c| c.contains(tagged)));
    // Asked again, on a boot or by the home: nothing is brought.
    run(&f, &p).unwrap();
    f.runner().keep().unwrap();
    assert_eq!(pulls(&f).len(), 1);
}

/// What its maker says is new comes with the version it is of, and not where
/// that version is only built again.
#[test]
fn the_newer_version_says_what_is_new() {
    let notes = daedalus_pins::Notes {
        new: vec!["Faster search".into()],
        ..Default::default()
    };
    let told = |version: &str, runs: &Plan| {
        let f = Fake::new();
        run(&f, runs).unwrap();
        let mut r = f.runner();
        r.tested = list_with(|a| {
            a.now.version = version.into();
            a.now.notes = Some(notes.clone());
        });
        let now = crate::node::containers::report(&mut r, None);
        let newer = now.apps[0].newer.clone().unwrap();
        (newer.version, newer.notes)
    };
    assert_eq!(told("3", &runs('a')), ("3".into(), Some(notes.clone())));
    let again = image('f').replace("app@", "app:3@");
    let mut a = app("a", 'f');
    a["runs"]["web"]["image"] = json!(again);
    assert_eq!(told("3+1", &plan(&[("a", a)])), ("3".into(), None));
}

#[test]
fn an_app_says_its_version_and_the_newer_tested_one() {
    let f = Fake::new();
    let newer = |f: &Fake| {
        let now = crate::node::containers::report(&mut with_list(f), None);
        let a = now.apps[0].clone();
        (a.version, a.newer.map(|n| (n.version, n.changes_data)))
    };
    let old = Some("1".to_string());
    run(&f, &runs('a')).unwrap();
    assert_eq!(newer(&f), (old.clone(), Some(("3".into(), true))));
    // What it keeps can be made again: nothing to be said of it.
    let mut a = app("a", 'b');
    a["folders"]["data"]["kind"] = json!("cache");
    run(&f, &plan(&[("a", a)])).unwrap();
    assert_eq!(newer(&f), (old.clone(), Some(("3".into(), false))));
    // The newest already.
    run(&f, &runs('c')).unwrap();
    assert_eq!(newer(&f).1, None);
    // Not in the list: the tag says which it is.
    run(&f, &runs('f')).unwrap();
    assert_eq!(newer(&f), (old, Some(("3".into(), true))));
    // Nor does the tag: a home's own choice. Never taken for an old one.
    run(&f, &chosen()).unwrap();
    assert_eq!(newer(&f), (Some("mine".into()), None));
    let ran = f.running();
    let why = move_on(&f).unwrap_err();
    assert_eq!(why, "There is no newer tested version of a.");
    assert!(with_list(&f).update("gone").is_err());
    assert_eq!(f.running(), ran);
}

/// Every part is known, or none moves; two apps with a database of one name
/// have each their own.
#[test]
fn the_parts_of_an_app_move_together() {
    let mut a = app("parts", 'd');
    let of = |name: &str, c: char| json!(format!("{name}@sha256:{}", c.to_string().repeat(64)));
    a["runs"]["web"]["image"] = of("example.org/page:5", 'd');
    a["runs"]["db"] = json!({"environment": {}, "mounts": []});
    a["runs"]["db"]["image"] = of("docker.io/library/postgres:18", 'f');
    let p = plan(&[("parts", a.clone())]);
    let to = Tested(&list()).updated(&p, "parts", "amd64").unwrap();
    let images = |p: &Plan| -> Vec<Value> {
        let runs = p.apps["parts"].runs.values();
        runs.map(|r| json!(r.image)).collect()
    };
    let database = of("docker.io/library/postgres:18", 'f');
    assert_eq!(images(&to), [database, of("example.org/page:6", 'e')]);
    // No build of the page for this one.
    assert!(Tested(&list()).updated(&p, "parts", "arm64").is_err());
    a["runs"]["db"]["image"] = of("docker.io/library/postgres:mine", '1');
    let own = plan(&[("parts", a)]);
    assert!(Tested(&list()).updated(&own, "parts", "amd64").is_err());
}

#[test]
fn an_update_that_starts_stays_and_one_that_does_not_goes_back() {
    let f = Fake::new();
    let both = plan(&[("a", app("a", 'a')), ("b", app("b", 'b'))]);
    run(&f, &both).unwrap();
    let (ran, born) = (f.running(), f.born("daedalus-b.web"));
    f.0.borrow_mut().broken.insert(image('c'));
    let why = move_on(&f).unwrap_err();
    let start = "The new version did not start, so the one before runs again, with everything as it was: a stops";
    assert!(why.starts_with(start), "{why}");
    assert_eq!(f.running(), ran);
    assert_eq!(f.0.borrow().disk.current, Some(both.clone()));

    // It starts and never answers: the same.
    f.0.borrow_mut().broken.clear();
    f.0.borrow_mut().mute.insert(image('c'));
    assert!(move_on(&f)
        .unwrap_err()
        .starts_with("The new version did not start"));
    assert_eq!(f.running(), ran);

    f.0.borrow_mut().mute.clear();
    move_on(&f).unwrap();
    assert_eq!(f.running()["daedalus-a.web"].0, image('c'));
    // The other app did not notice any of it.
    assert_eq!(f.born("daedalus-b.web"), born);
    f.runner().go_back("a", true).unwrap();
    assert_eq!(f.0.borrow().disk.current, Some(both));
}

/// The home's plan has the version from before the press for as long as its own
/// catalog does.
#[test]
fn an_order_of_the_home_takes_no_app_back_to_an_older_version() {
    let f = Fake::new();
    let mut put = runs('a');
    let ordered = |f: &Fake, put: &Plan, delete: &[&str]| {
        let going = if put.apps.is_empty() { &["a"][..] } else { &[] };
        with_list(f)
            .carry(&order(put.clone(), going, delete))
            .unwrap();
        f.running().get("daedalus-a.web").map(|a| a.0.clone())
    };
    assert_eq!(ordered(&f, &put, &[]), Some(image('a')));
    move_on(&f).unwrap();
    // It is still told what the home wants of it, on the version it has.
    let runs_on = |put: &mut Plan, value: &str| {
        let web = put.apps.get_mut("a").unwrap().runs.get_mut("web").unwrap();
        web.environment
            .insert("NEW".into(), serde_json::from_value(json!(value)).unwrap());
    };
    runs_on(&mut put, "1");
    assert_eq!(ordered(&f, &put, &[]), Some(image('c')));
    let has = |f: &Fake| f.0.borrow().disk.current.clone().unwrap().apps["a"].clone();
    assert!(has(&f).runs["web"].environment.contains_key("NEW"));
    // Off, with what it kept, and put here again.
    assert_eq!(ordered(&f, &plan(&[]), &[]), None);
    assert_eq!(ordered(&f, &put, &[]), Some(image('c')));
    // A version the list does not know is the home's to say.
    assert_eq!(ordered(&f, &chosen(), &[]), Some(image('f')));
    // With what it kept gone, there is nothing an older one cannot read.
    assert_eq!(ordered(&f, &plan(&[]), &["a"]), None);
    assert_eq!(ordered(&f, &put, &[]), Some(image('a')));
    // Its owner went back: so it stays.
    move_on(&f).unwrap();
    f.runner().go_back("a", true).unwrap();
    assert_eq!(ordered(&f, &put, &[]), Some(image('a')));
    ordered(&f, &plan(&[]), &[]);
    assert_eq!(ordered(&f, &put, &[]), Some(image('a')));
}

/// The list says the version the home knows of. Another one that is there was
/// chosen at this computer, and stays, even one that is not on the list of
/// tested versions.
#[test]
fn a_version_chosen_here_stays_and_the_one_the_home_knows_goes_on() {
    let f = Fake::new();
    let says = |f: &Fake, put: Plan, had: Option<Plan>| {
        let had = had.map(|p| ("a".into(), images(&p.apps["a"])));
        let c = Carry {
            had: had.into_iter().collect(),
            ..order(put, &[], &[])
        };
        with_list(f).carry(&c).unwrap();
        f.running()["daedalus-a.web"].0.clone()
    };
    assert_eq!(says(&f, runs('a'), None), image('a'));
    // The home has another plan now, for the version that is there.
    assert_eq!(says(&f, runs('d'), Some(runs('a'))), image('d'));
    // It does not know of this one.
    run(&f, &chosen()).unwrap();
    assert_eq!(says(&f, runs('d'), Some(runs('d'))), image('f'));
    // And with what it knows, the next plan is taken.
    assert_eq!(says(&f, runs('d'), Some(chosen())), image('d'));
    // But no older version, whatever it knows.
    run(&f, &runs('a')).unwrap();
    move_on(&f).unwrap();
    assert_eq!(says(&f, runs('a'), Some(moved())), image('c'));
}

#[test]
fn a_power_cut_in_an_update_leaves_one_version_or_the_other() {
    let ran = || {
        let f = Fake::new();
        run(&f, &runs('a')).unwrap();
        f
    };
    cut_everywhere(&ran, &|f| move_on(f).unwrap(), &|f, at| {
        let current = f.0.borrow().disk.current.clone().unwrap();
        assert!(current == runs('a') || current == moved(), "{at}");
        holds_only(f, &current, at);
    });
}

#[test]
fn without_the_internet_an_update_touches_nothing() {
    let f = Fake::new();
    run(&f, &runs('a')).unwrap();
    let ran = f.running();
    let gone = Err(checks::NO_ANSWER.into());
    f.0.borrow_mut().sizes.insert(image('c'), gone);
    let mut r = with_list(&f);
    let why = r.update("a").unwrap_err();
    assert_eq!(
        why,
        "a could not be downloaded from example.org: it does not answer now. Nothing was started."
    );
    // It waits, and is not a refusal; a registry that says no is one.
    assert!(r.offline);
    f.0.borrow_mut()
        .sizes
        .insert(image('c'), Err("it answered 404".into()));
    let mut r = with_list(&f);
    assert!(r.update("a").is_err() && !r.offline);
    assert_eq!(f.running(), ran);
    assert!(!f
        .0
        .borrow()
        .did
        .iter()
        .any(|c| *c == format!("pull --quiet {}", image('c'))));
}

#[test]
fn an_app_with_no_build_for_this_processor_says_so_before_any_download() {
    let f = Fake::new();
    f.0.borrow_mut().arm = true;
    let page = |c: char| format!("example.org/page:6@sha256:{}", c.to_string().repeat(64));
    let mut a = app("parts", 'e');
    a["runs"]["web"]["image"] = json!(page('e'));
    let why = with_list(&f).may_add(&plan(&[("parts", a)])).unwrap_err();
    let no = "does not run on this computer: its maker has no build for its processor";
    assert_eq!(why, format!("parts {no} (arm64). Nothing was started."));
    assert!(f.0.borrow().did.is_empty(), "podman was not even asked");
    // One the list does not know: its registry says it, before a pull too.
    let none = Err(checks::NO_BUILD.into());
    f.0.borrow_mut().sizes.insert(image('f'), none);
    let why = run(&f, &runs('f')).unwrap_err();
    assert_eq!(why, format!("a {no} (amd64). Nothing was started."));
    assert!(!pulled(&f));
}

/// A version that is there and cannot come is named, with the reason, and
/// pressing Update says the same.
#[test]
fn a_newer_version_that_cannot_come_says_why() {
    let f = Fake::new();
    run(&f, &runs('a')).unwrap();
    let ran = f.running();
    let waits = |f: &Fake, list: &Arc<List>| {
        let mut r = f.runner();
        r.tested = list.clone();
        let newer = crate::node::containers::report(&mut r, None).apps[0]
            .newer
            .clone()
            .unwrap();
        assert_eq!(newer.version, "3");
        assert_eq!(r.update("a").err(), newer.waits);
        newer.waits.unwrap()
    };
    let too_old = list_with(|a| a.now.comes_from = Some("2".into()));
    assert_eq!(
        waits(&f, &too_old),
        "a cannot go there from version 1, which runs here."
    );
    let needs = list_with(|a| a.now.needs = vec!["wings".into()]);
    assert_eq!(
        waits(&f, &needs),
        "This computer needs a newer Daedalus first."
    );
    let elsewhere = list_with(|a| {
        a.now.builds.remove("linux-x64");
    });
    assert_eq!(
        waits(&f, &elsewhere),
        "Its maker has no build of it for this computer’s processor (amd64)."
    );
    assert_eq!(f.running(), ran);
}

/// A list that came later: the step in between is taken first, then the last.
/// Version 2 of `a`, as the list has it.
fn two(a: &daedalus_pins::Thing) -> daedalus_pins::Release {
    let mut two = a.now.clone();
    two.version = "2".into();
    two.from = Some("example.org/app:2".into());
    two.builds.get_mut("linux-x64").unwrap().digest = format!("sha256:{}", "b".repeat(64));
    two
}

#[test]
fn a_stop_on_the_way_is_not_jumped_over() {
    let stop = list_with(|a| {
        a.before = vec![two(a)];
        a.now.comes_from = Some("2".into());
    });
    let f = Fake::new();
    run(&f, &runs('a')).unwrap();
    let mut r = f.runner();
    r.tested = stop;
    for (version, image) in [("2", image('b')), ("3", image('c'))] {
        let newer = crate::node::containers::report(&mut r, None).apps[0]
            .newer
            .clone()
            .unwrap();
        assert_eq!((newer.version.as_str(), newer.waits), (version, None));
        r.update("a").unwrap();
        assert_eq!(f.running()["daedalus-a.web"].0, image);
    }
    assert!(crate::node::containers::report(&mut r, None).apps[0]
        .newer
        .is_none());
}

/// The same version has a fingerprint for each processor. A server's lock has
/// that of all of them together: it is the same version all the same.
#[test]
fn the_same_version_by_another_fingerprint_is_not_newer() {
    let list = list();
    let tested = Tested(&list);
    let together = plan(&[("a", {
        let mut a = app("a", 'd');
        a["runs"]["web"]["image"] = json!(image('d').replace("app@", "app:3@"));
        a
    })]);
    let a = &together.apps["a"];
    assert_eq!(tested.newer("a", a, "amd64"), None);
    assert_eq!(tested.version("a", a).as_deref(), Some("3"));
    #[cfg(feature = "controller")]
    {
        let arm = format!("example.org/app:3@sha256:{}", "8".repeat(64));
        let on = |lists: &[&List], image: &str| tested::on(lists, image, "aarch64");
        assert_eq!(on(&[&list], &image('c')).as_ref(), Some(&arm));
        assert_eq!(on(&[&list], &image('d')), Some(image('d')));
        assert_eq!(on(&[&list], &arm).as_ref(), Some(&arm));
        // A later list has gone on without this version: the agent's own still has it.
        let mut later = List::clone(&list);
        later.things.remove("a");
        assert_eq!(on(&[&later, &list], &image('c')).as_ref(), Some(&arm));
        // One that is for another processor alone is not sent.
        let mut alone = List::clone(&list);
        let a = alone.things.get_mut("a").unwrap();
        a.now.builds.remove("linux-arm64");
        assert_eq!(on(&[&alone], &image('c')), None);
    }
}

/// Whoever signs a list can offer a version, and not another image in its place.
#[test]
fn an_update_is_never_another_repository() {
    let other = list_with(|a| {
        let was = a.now.clone();
        a.now.from = Some("example.net/theirs:3".into());
        a.before = vec![daedalus_pins::Release {
            version: "1".into(),
            from: Some("example.org/app:1".into()),
            ..was
        }];
    });
    let old = runs_tagged("1");
    assert_eq!(Tested(&other).newer("a", &old.apps["a"], "amd64"), None);
    assert!(Tested(&list())
        .newer("a", &old.apps["a"], "amd64")
        .is_some());
}

fn runs_tagged(tag: &str) -> Plan {
    let mut a = app("a", 'a');
    a["runs"]["web"]["image"] = json!(image('a').replace("app@", &format!("app:{tag}@")));
    plan(&[("a", a)])
}

/// A home that knows an older version orders another answer: the parts that run
/// stay on the newer one, and a part that comes is of that version too.
#[test]
fn another_answer_takes_no_app_back_to_an_older_version() {
    let tagged = |tag: &str, c: char| json!(image(c).replace("app@", &format!("app:{tag}@")));
    let of = |tag: &str, c: char, more: bool| {
        let mut a = app("a", c);
        a["runs"]["web"]["image"] = tagged(tag, c);
        if more {
            let mut find = a["runs"]["web"].clone();
            find["mounts"] = json!([]);
            a["runs"]["find"] = find;
        }
        plan(&[("a", a)])
    };
    for (had, asked) in [(false, false), (false, true), (true, false), (true, true)] {
        let f = Fake::new();
        run(&f, &of("3", 'c', had)).unwrap();
        let after = with_list(&f).merged(&order(of("2", 'b', asked), &[], &[]));
        let images: Vec<_> = after.apps["a"]
            .runs
            .values()
            .map(|r| json!(r.image))
            .collect();
        let parts = 1 + usize::from(asked);
        assert_eq!(images, vec![tagged("3", 'c'); parts], "{had} {asked}");
    }
    // On the home's own computer the images here stay, also the older ones: an
    // update alone brings another version, and a part that comes is of this one.
    let f = Fake::new();
    run(&f, &of("2", 'b', false)).unwrap();
    let mut newest = order(of("3", 'c', true), &[], &[]);
    newest.had = [("a".to_string(), BTreeMap::new())].into();
    let mut r = with_list(&f);
    r.tested = list_with(|a| a.before = vec![two(a)]);
    let after = r.merged(&newest);
    let images = after.apps["a"].runs.values().map(|r| json!(r.image));
    assert_eq!(images.collect::<Vec<_>>(), vec![tagged("2", 'b'); 2]);
    // A newer order is carried out as it stands.
    let f = Fake::new();
    run(&f, &of("2", 'b', false)).unwrap();
    let newer = of("3", 'c', true);
    let after = with_list(&f).merged(&order(newer.clone(), &[], &[]));
    assert_eq!(after.apps, newer.apps);
}
