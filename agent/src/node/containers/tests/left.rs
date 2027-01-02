//! What people brought to an app that is gone, deleted for good (left.rs).

use super::disks::{carry, put, with_disk};
use super::goes::order;
use super::library::{photos, photos_at};
use super::*;
use crate::node::containers::{ContainersReport, LeftAsk};

const AT: &str = "/mnt/films/uru-apps/a/photos";

fn ask() -> LeftAsk {
    LeftAsk {
        app: "a".into(),
        folder: "photos".into(),
    }
}

fn delete(f: &Fake) -> Result<String, String> {
    f.runner().delete_left(&ask())
}

fn report(f: &Fake) -> ContainersReport {
    super::super::report(&mut f.runner(), None)
}

/// `a` is gone, its photos are not, and `b` runs.
fn here() -> Fake {
    let f = Fake::new();
    run(&f, &plan(&[("a", photos('1')), ("b", app("b", '1'))])).unwrap();
    f.runner().remove_app("a", true).unwrap();
    f
}

fn on_a_disk() -> Fake {
    let f = with_disk();
    carry(&f, &put('1', "films-1")).unwrap();
    f.runner().carry(&order(plan(&[]), &["a"], &["a"])).unwrap();
    f
}

/// Nothing speaks of it, and `b` noticed nothing.
fn gone(f: &Fake, at: &str) {
    let w = f.0.borrow();
    assert!(!w.folders.keys().any(|p| p.contains("/a/")), "{at}");
    assert!(w.disk.libraries.is_empty(), "{at}");
    assert!(!w.places.contains_key("a"), "{at}");
    assert!(w.folders.contains_key(&kept_at("b", "data")), "{at}");
    drop(w);
    assert_eq!(f.running().len(), 1, "{at}");
}

#[test]
fn it_goes_for_good_wherever_the_power_goes() {
    for before in [here, on_a_disk] {
        let f = before();
        let left = report(&f).libraries.remove(0);
        assert!(left.left && !left.yours && !left.going);
        assert_eq!(left.size, Some(1_000_000_000));
        assert_eq!(delete(&f).unwrap(), "What people brought to a is deleted.");
        gone(&f, "whole");
        cut_at_each(4, &before, &|f| drop(delete(f).unwrap()), &|f, at| {
            // Cut before it was written down, nothing was touched.
            if !f.0.borrow().disk.libraries.is_empty() {
                assert!(!f.0.borrow().disk.libraries.values().any(|l| l.going));
                delete(f).unwrap();
            }
            gone(f, at);
            assert!(delete(f).unwrap_err().contains("not there any more"));
        });
    }
}

/// Nothing is deleted, and it says why.
fn stays(f: &Fake, path: &str, why: &str) {
    let said = delete(f).unwrap_err();
    assert!(said.contains(why), "{said}");
    let w = f.0.borrow();
    assert!(w.data.by.contains_key(path), "{why}");
    assert!(w.disk.libraries.values().all(|l| !l.going), "{why}");
}

#[test]
fn what_an_app_has_to_do_with_stays() {
    let f = Fake::new();
    run(&f, &plan(&[("a", photos('1')), ("b", app("b", '1'))])).unwrap();
    stays(&f, &photos_at(), "a uses it");
    f.runner().remove_app("a", false).unwrap();
    stays(&f, &photos_at(), "Delete its data first");

    // Another app was given that folder.
    let f = here();
    let place = json!({"b": {"films": {"at": format!("{}/2026", photos_at())}}});
    f.0.borrow_mut().places = serde_json::from_value(place).unwrap();
    stays(&f, &photos_at(), "b uses it");

    // Another app left something in it.
    let f = here();
    {
        let mut w = f.0.borrow_mut();
        let mut other = w.disk.libraries[&photos_at()].clone();
        (other.app, other.name) = ("c".into(), "Films".into());
        (w.disk.libraries).insert(format!("{}/films", photos_at()), other);
    }
    stays(&f, &photos_at(), "Films uses it");
}

#[test]
fn with_its_disk_away_nothing_is_deleted_nor_in_its_place() {
    let f = on_a_disk();
    f.0.borrow_mut().disks.clear();
    stays(&f, AT, "not connected");
    (f.0.borrow_mut().disks).insert("/mnt/films".into(), "other".into());
    stays(&f, AT, "not connected");
    let why = report(&f).may_delete(&ask()).unwrap_err();
    assert!(why.contains("not connected"), "{why}");
}

/// The record says it, whatever anybody asks.
#[test]
fn a_folder_a_person_chose_is_theirs() {
    let f = on_a_disk();
    {
        let mut w = f.0.borrow_mut();
        let l = w.disk.libraries.remove(AT).unwrap();
        w.disk.libraries.insert("/mnt/films/holidays".into(), l);
        let place = w.places.get_mut("a").and_then(|p| p.get_mut("photos"));
        place.unwrap().at = "/mnt/films/holidays".into();
        w.folders.insert("/mnt/films/holidays".into(), "7:7".into());
        w.data.by.insert("/mnt/films/holidays".into(), "1".into());
    }
    stays(&f, "/mnt/films/holidays", "Somebody chose that folder");
    assert!(report(&f).libraries[0].yours);
    let why = report(&f).may_delete(&ask()).unwrap_err();
    assert!(why.contains("Somebody chose that folder"), "{why}");
}

#[test]
fn a_link_in_its_place_is_left_as_it_is() {
    let f = here();
    (f.0.borrow_mut().folders).insert(photos_at(), "link".into());
    stays(&f, &photos_at(), "goes through a link");
}

#[test]
fn another_disk_connected_inside_it_is_not_emptied() {
    let f = here();
    let inside = format!("{}/2019", photos_at());
    (f.0.borrow_mut().disks).insert(inside, "other".into());
    stays(&f, &photos_at(), "Another disk is connected at");
}

#[test]
fn what_could_not_be_deleted_says_so_and_can_be_asked_again() {
    let f = on_a_disk();
    f.0.borrow_mut().shut.insert(AT.into());
    let why = delete(&f).unwrap_err();
    assert!(why.starts_with("Not all of it was deleted."), "{why}");
    let left = report(&f).libraries.remove(0);
    assert_eq!((left.going, left.stays), (false, Some(why)));
    f.0.borrow_mut().shut.clear();
    delete(&f).unwrap();
    gone(&f, "again");
}

/// A Mac whose older Linux kept the apps elsewhere (os/brought.rs).
#[test]
fn the_other_folder_is_given_to_an_app_that_does_not_run() {
    let f = Fake::new();
    run(&f, &plan(&[("a", app("a", '1')), ("b", app("b", '1'))])).unwrap();
    let why = f.runner().other("a").unwrap_err();
    assert!(why.contains("no other folder of a here"), "{why}");
    let beside = crate::os::brought::Beside {
        app: "a".into(),
        at: 1,
        size: 2,
    };
    f.0.borrow_mut().beside = vec![beside.clone()];
    assert_eq!(report(&f).beside, [beside]);
    // It starts again with what it finds there; the other app noticed nothing.
    let was = f.0.borrow().starts;
    f.runner().other("a").unwrap();
    assert_eq!(f.0.borrow().others, ["a"]);
    assert_eq!(f.0.borrow().starts, was + 1);
    assert_eq!(f.running().len(), 2);
}
