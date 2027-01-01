//! Orders of the home, and an app that leaves (goes.rs).

use super::*;

pub(super) fn order(put: Plan, going: &[&str], delete: &[&str]) -> Carry {
    let set = |of: &[&str]| of.iter().map(|id| id.to_string()).collect();
    Carry {
        put,
        going: set(going),
        delete: set(delete),
        fresh: BTreeSet::new(),
        gone: BTreeSet::new(),
        had: Default::default(),
        disks: Default::default(),
    }
}

#[test]
fn an_order_leaves_what_it_does_not_name() {
    let f = Fake::new();
    run(&f, &plan(&[("a", app("a", 'a')), ("b", app("b", 'b'))])).unwrap();
    // The home calls this computer something else by now.
    let mut put = plan(&[("c", app("c", 'c'))]);
    put.machine = "studio".into();
    f.runner().carry(&order(put, &[], &[])).unwrap();
    let all = [
        ("a", app("a", 'a')),
        ("b", app("b", 'b')),
        ("c", app("c", 'c')),
    ];
    holds_only(&f, &plan(&all), "put");
    let now = f.0.borrow().disk.current.clone().unwrap();
    assert_eq!(now.machine, "desk");
    let was = f.0.borrow().boxes["daedalus-a.web"].clone();
    f.runner().carry(&order(plan(&[]), &["c"], &[])).unwrap();
    holds_only(&f, &plan(&all[..2]), "taken off");
    assert!(f.0.borrow().folders.contains_key(&data("c")));
    assert_eq!(
        f.0.borrow().boxes["daedalus-a.web"],
        was,
        "a noticed nothing"
    );
}

#[test]
fn a_folder_another_app_uses_is_not_deleted_and_nothing_stops() {
    let f = Fake::new();
    let mut c = app("c", 'c');
    c["folders"]["data"] = json!({"kind": "state", "owner": "b"});
    let p = plan(&[("b", app("b", 'b')), ("c", c)]);
    run(&f, &p).unwrap();
    let no = f.runner().carry(&order(plan(&[]), &["b"], &["b"]));
    assert_eq!(no.unwrap_err(), "c uses its folders. Nothing was removed.");
    holds_only(&f, &p, "refused");
    assert!(f.0.borrow().folders.contains_key(&data("b")));
}

#[test]
fn deleted_is_gone_wherever_the_power_goes() {
    let both = plan(&[("a", locked("a", 'a')), ("b", locked("b", 'b'))]);
    let one = plan(&[("b", locked("b", 'b'))]);
    let before = || {
        let f = Fake::new();
        run(&f, &both).unwrap();
        f
    };
    let go = |f: &Fake| {
        let gone = order(plan(&[]), &["a"], &["a"]);
        f.runner().carry(&gone).unwrap();
    };
    cut_everywhere(&before, &go, &|f, at| {
        // The order is asked again until it is answered.
        go(f);
        holds_only(f, &one, at);
        let w = f.0.borrow();
        assert!(!w.folders.contains_key(&data("a")), "{at}");
        assert!(w.folders.contains_key(&data("b")), "{at}");
        let secrets: Vec<_> = w.secrets.keys().cloned().collect();
        assert_eq!(secrets, ["b/own"], "{at}");
        assert_eq!(w.notes.len(), 1, "{at}");
    });
}

#[test]
fn a_first_start_that_was_cut_begins_again_from_nothing() {
    let data = &kept_at("c", "data");
    let before = || {
        let f = Fake::new();
        run(&f, &plan(&[("a", app("a", 'a'))])).unwrap();
        f
    };
    let go = |f: &Fake| {
        let mut c = order(plan(&[("c", app("c", 'c'))]), &[], &[]);
        c.fresh = ["c".to_string()].into();
        f.runner().carry(&c).unwrap();
    };
    cut_everywhere(&before, &go, &|f, at| {
        let (runs, had) = {
            let mut w = f.0.borrow_mut();
            let now = w.disk.current.as_ref();
            let runs = now.is_some_and(|p| p.apps.contains_key("c"));
            let there = w.folders.get_mut(data);
            (runs, there.map(|o| std::mem::replace(o, "used".into())))
        };
        go(f);
        let both = [("a", app("a", 'a')), ("c", app("c", 'c'))];
        holds_only(f, &plan(&both), at);
        let w = f.0.borrow();
        // Once it ran, what is in it is somebody's.
        let used = w.folders[data] == "used";
        assert_eq!(used, runs && had.is_some(), "{at}");
        assert_eq!(w.folders[&kept_at("a", "data")], "70:70", "{at}");
    });
}

#[test]
fn a_folder_a_person_chose_is_theirs_and_stays() {
    let f = Fake::new();
    let films = "/mnt/films/seen";
    f.0.borrow_mut()
        .folders
        .insert(films.into(), "alice".into());
    f.0.borrow_mut()
        .disks
        .insert("/mnt/films".into(), "films-1".into());
    f.runner().place("a", "data", Some(films)).unwrap();
    run(&f, &plan(&[("a", app("a", 'a'))])).unwrap();
    f.runner().carry(&order(plan(&[]), &["a"], &["a"])).unwrap();
    assert!(f.running().is_empty());
    assert!(f.0.borrow().folders.contains_key(films));
}

/// `a` with a secret and a picked folder beside `b`, which share nothing.
fn two_apps() -> Fake {
    let f = Fake::new();
    let mut a = locked("a", 'a');
    a["folders"]["films"] = json!({"kind": "library", "owner": "a"});
    f.0.borrow_mut()
        .folders
        .insert("/mnt/films".into(), "0:0".into());
    f.runner().place("a", "films", Some("/mnt/films")).unwrap();
    run(&f, &plan(&[("a", a), ("b", app("b", 'b'))])).unwrap();
    f
}

/// Nothing of `a` but what a person picked for it.
fn only_b(f: &Fake, at: &str) {
    holds_only(f, &plan(&[("b", app("b", 'b'))]), at);
    let w = f.0.borrow();
    let folders: Vec<&str> = w.folders.keys().map(String::as_str).collect();
    assert_eq!(folders, [&data("b"), "/mnt/films"], "{at}");
    assert_eq!(w.images.len(), 1, "{at}: its image is nobody else's");
    assert!(w.secrets.is_empty() && w.notes.is_empty(), "{at}");
    // It is found again where it was.
    assert_eq!(w.places["a"]["films"].at, "/mnt/films", "{at}");
    assert!(!w.disk.folders.values().any(|made| made.app == "a"), "{at}");
    assert_eq!((&w.disk.removing, &w.disk.previous), (&None, &None), "{at}");
}

#[test]
fn an_app_goes_and_its_data_stays_unless_it_is_said_too() {
    let f = two_apps();
    let mut r = f.runner();
    let said = r.goes("a").unwrap();
    assert!(said.contains("Its data is 1.0 GB in /d/apps/a."), "{said}");
    assert!(said.contains("passwords and keys of its own"), "{said}");
    assert!(said.contains("/mnt/films is yours and stays"), "{said}");
    assert_eq!(f.running().len(), 2, "to ask changes nothing");

    let was = f.0.borrow().secrets.clone();
    let said = r.remove_app("a", false).unwrap();
    assert!(said.contains("Its data is in /d/apps/a"), "{said}");
    holds_only(&f, &plan(&[("b", app("b", 'b'))]), "kept");
    assert!(f.0.borrow().folders.contains_key(&data("a")));
    assert_eq!(f.0.borrow().secrets, was);
    assert_eq!(r.kept(), ["a"]);
    assert!(r.remove_app("a", false).unwrap_err().contains("was kept"));
    // It comes back on what it had.
    r.go_back("a", false).unwrap();
    assert_eq!(f.0.borrow().secrets, was);
    assert_eq!((f.running().len(), f.0.borrow().minted), (2, 1));
    // Gone, then its data at a later word.
    r.remove_app("a", false).unwrap();
    let said = r.remove_app("a", true).unwrap();
    assert!(said.contains("/mnt/films is yours and was not touched"));
    only_b(&f, "later");
    assert!(r.kept().is_empty());
    // What is left of it is the person's, and it still says where that is.
    let said = r.goes("a").unwrap();
    assert!(said.contains("It has no data here."), "{said}");
    assert!(said.contains("/mnt/films is yours and stays"), "{said}");
    assert!(r.go_back("a", true).is_err());
}

#[test]
fn an_app_and_its_data_go_at_once_while_it_runs_wherever_the_power_goes() {
    let gone = |f: &Fake| drop(f.runner().remove_app("a", true).unwrap());
    let f = two_apps();
    gone(&f);
    only_b(&f, "whole");
    cut_everywhere(&two_apps, &gone, &|f, at| {
        // Said and not yet written down is not said; asked again, it goes on.
        if f.running().len() == 2 {
            gone(f);
        }
        only_b(f, at);
    });
    // Without its data, a cut never takes any.
    let kept = |f: &Fake| drop(f.runner().remove_app("a", false).unwrap());
    cut_everywhere(&two_apps, &kept, &|f, at| {
        let w = f.0.borrow();
        assert!(w.folders.contains_key(&data("a")), "{at}");
        assert_eq!((w.secrets.len(), w.notes.len()), (1, 1), "{at}");
    });
}

#[test]
fn data_that_may_not_go_stops_nothing() {
    let refused = |f: &Fake, app: &str| {
        let was = f.0.borrow().disk.clone();
        let why = f.runner().remove_app(app, true).unwrap_err();
        assert_eq!(f.0.borrow().disk, was);
        assert_eq!(f.running().len(), was.current.unwrap().apps.len());
        why
    };
    // What is no app's name is never a path.
    for no in ["..", ".", "", "a/data", "../b", "a,b", "nobody"] {
        refused(&two_apps(), no);
    }
    // Its folder was made a link to somewhere else.
    let f = two_apps();
    f.0.borrow_mut()
        .folders
        .insert("/d/apps/a".into(), "link".into());
    assert!(refused(&f, "a").contains("goes through a link"));
    // Another disk is connected in it.
    let f = two_apps();
    let usb = kept_at("a", "data/usb");
    (f.0.borrow_mut().disks).insert(usb.clone(), "x".into());
    assert!(refused(&f, "a").contains(&usb));
    // Another app reads it.
    let f = Fake::new();
    let mut b = app("b", 'b');
    b["folders"]["data"]["owner"] = json!("a");
    let both = plan(&[("a", app("a", 'a')), ("b", b)]);
    if run(&f, &both).is_ok() {
        assert!(refused(&f, "a").contains("remove that one first"));
    }
}

/// `a` and `b` with one image, `c` with its own; each has a cache.
fn three_with_caches() -> Fake {
    let f = Fake::new();
    let with = |id: &str, image| {
        let mut a = app(id, image);
        a["folders"]["seen"] = json!({"kind": "cache", "owner": id});
        let mount = json!({"folder": "seen", "target": "/seen"});
        a["runs"]["web"]["mounts"]
            .as_array_mut()
            .unwrap()
            .push(mount);
        a
    };
    let all = [
        ("a", with("a", 'd')),
        ("b", with("b", 'd')),
        ("c", with("c", 'c')),
    ];
    run(&f, &plan(&all)).unwrap();
    f
}

/// Where what it keeps is.
fn data(app: &str) -> String {
    kept_at(app, "data")
}

fn folder_gone(f: &Fake, app: &str) -> Result<(), String> {
    let mut c = order(plan(&[]), &[app], &[]);
    c.gone = [app.to_string()].into();
    f.runner().carry(&c)
}

#[test]
fn an_app_without_a_folder_leaves_its_data_alone_wherever_the_power_goes() {
    let gone = |f: &Fake| folder_gone(f, "c").unwrap();
    cut_everywhere(&three_with_caches, &gone, &|f, at| {
        // It is seen again until nothing is left.
        gone(f);
        let w = f.0.borrow();
        assert!(
            !w.folders.keys().any(|k| k.starts_with("/d/cache/c")),
            "{at}"
        );
        for stays in [&data("c"), "/d/cache/a/seen", "/d/cache/b/seen"] {
            assert!(w.folders.contains_key(stays), "{at}: {stays}");
        }
        assert_eq!(w.images.len(), 1, "{at}: its image is nobody else's");
        drop(w);
        assert_eq!(f.runner().leaves(), Vec::<String>::new(), "{at}");
        assert_eq!(f.runner().kept(), ["c"], "{at}");
    });
}

#[test]
fn an_image_two_apps_share_and_a_cache_that_is_not_its_own_stay() {
    let f = three_with_caches();
    folder_gone(&f, "a").unwrap();
    assert_eq!(f.0.borrow().images.len(), 2, "b uses it too");
    assert!(f.0.borrow().folders.contains_key(&data("a")));
    // Switched off it may come back, so nothing goes until its folder does.
    let f = three_with_caches();
    f.runner().carry(&order(plan(&[]), &["c"], &[])).unwrap();
    assert!(f.0.borrow().folders.contains_key("/d/cache/c/seen"));
    assert_eq!(f.runner().leaves(), ["c"]);
    folder_gone(&f, "c").unwrap();
    assert!(!f.0.borrow().folders.contains_key("/d/cache/c/seen"));
    assert_eq!(f.0.borrow().images.len(), 1);
    // What is no cache of its own: a link, and another disk in it.
    let f = three_with_caches();
    f.0.borrow_mut()
        .folders
        .insert("/d/cache/c".into(), "link".into());
    assert!(folder_gone(&f, "c")
        .unwrap_err()
        .contains("goes through a link"));
    let f = three_with_caches();
    (f.0.borrow_mut().disks).insert("/d/cache/c/seen/usb".into(), "x".into());
    assert!(folder_gone(&f, "c")
        .unwrap_err()
        .contains("/d/cache/c/seen/usb"));
    assert!(f.0.borrow().folders.contains_key("/d/cache/c/seen"));
    // A cache a person put among their files is theirs.
    let f = Fake::new();
    let films = "/mnt/films/seen";
    f.0.borrow_mut().folders.insert(films.into(), "0:0".into());
    f.runner().place("a", "seen", Some(films)).unwrap();
    let mut a = app("a", 'a');
    a["folders"]["seen"] = json!({"kind": "cache", "owner": "a"});
    run(&f, &plan(&[("a", a)])).unwrap();
    folder_gone(&f, "a").unwrap();
    assert!(f.0.borrow().folders.contains_key(films));
}
