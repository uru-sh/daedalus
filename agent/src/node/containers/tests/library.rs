//! What a person brought to an app stays, whatever goes (library.rs).

use super::goes::order;
use super::*;
use crate::node::containers::{load, save_at, Libraries};

pub(super) fn photos_at() -> String {
    kept_at("a", "photos")
}

/// `a` with a database, its photos, and a secret that opens the first.
pub(super) fn photos(image: char) -> Value {
    let mut a = locked("a", image);
    a["folders"]["photos"] = json!({"kind": "library", "owner": "a", "user": 7});
    let mount = json!({"folder": "photos", "target": "/photos"});
    let mounts = a.pointer_mut("/runs/web/mounts").unwrap();
    mounts.as_array_mut().unwrap().push(mount);
    a
}

fn before() -> Fake {
    let f = Fake::new();
    run(&f, &plan(&[("a", photos('1')), ("b", app("b", '1'))])).unwrap();
    f
}

/// The photos alone are left of `a`, with what was in them.
fn only_photos(f: &Fake, at: &str) {
    let w = f.0.borrow();
    let its: Vec<_> = w.folders.keys().filter(|p| p.contains("/a/")).collect();
    assert_eq!(its, [&photos_at()], "{at}");
    assert_eq!(w.folders[&photos_at()], "7:7", "{at}");
    assert_eq!(w.data.by[&photos_at()], "1", "{at}");
    assert!(w.secrets.is_empty(), "{at}");
    assert!(w.folders.contains_key(&kept_at("b", "data")), "{at}");
}

#[test]
fn its_data_goes_and_its_photos_stay_wherever_the_power_goes() {
    let gone = |f: &Fake| drop(f.runner().remove_app("a", true).unwrap());
    let f = before();
    let said = f.runner().goes("a").unwrap();
    assert!(said.contains("Its data is 1.0 GB in "), "{said}");
    let stays = format!(
        "\"photos\" stays in {}. Install it again and it is there.",
        photos_at()
    );
    assert!(said.contains(&stays), "{said}");
    let said = f.runner().remove_app("a", true).unwrap();
    assert!(said.contains(&stays), "{said}");
    only_photos(&f, "whole");
    cut_everywhere(&before, &gone, &|f, at| {
        if f.running().len() == 2 {
            gone(f);
        }
        only_photos(f, at);
        // The home may put it where it likes now, and it is asked no more.
        assert!(!f.0.borrow().disk.keeps("a"), "{at}");
        assert!(f.runner().kept().is_empty(), "{at}");
        // Asked again, also by the home, it finds nothing to do.
        gone(f);
        f.runner().carry(&order(plan(&[]), &["a"], &["a"])).unwrap();
        only_photos(f, at);
    });
}

/// The order of the home, and the photos found by the app when it is back:
/// also where its first start was cut and begins again from nothing.
#[test]
fn installed_again_it_finds_its_photos_wherever_the_power_goes() {
    let deleted = || {
        let f = before();
        f.runner().carry(&order(plan(&[]), &["a"], &["a"])).unwrap();
        only_photos(&f, "deleted");
        f
    };
    let again = |f: &Fake| {
        let mut c = order(plan(&[("a", photos('1'))]), &[], &[]);
        c.fresh = ["a".to_string()].into();
        f.runner().carry(&c).unwrap();
    };
    cut_everywhere(&deleted, &again, &|f, at| {
        assert_eq!(f.0.borrow().data.by[&photos_at()], "1", "{at}");
        again(f);
        assert_eq!(f.running().len(), 2, "{at}");
        let w = f.0.borrow();
        assert_eq!(w.data.by[&photos_at()], "1", "{at}");
        assert!(w.disk.keeps("a"), "{at}: it has data of its own again");
    });
    // One that does not start takes back what it made, and no photo.
    let f = deleted();
    f.0.borrow_mut().broken.insert(image('2'));
    let mut c = order(plan(&[("a", photos('2'))]), &[], &[]);
    c.fresh = ["a".to_string()].into();
    f.runner().carry(&c).unwrap_err();
    let w = f.0.borrow();
    assert!(w.data.by[&photos_at()].starts_with('1'));
    assert!(!w.folders.contains_key(&kept_at("a", "data")));
}

#[test]
fn taken_off_it_is_all_there_and_photos_nobody_has_are_no_photos() {
    let f = before();
    let mut r = f.runner();
    let said = r.remove_app("a", false).unwrap();
    assert!(said.contains("Its data is in "), "{said}");
    assert!(f.0.borrow().disk.keeps("a"));
    // Nothing was ever put in it.
    f.0.borrow_mut().data.by.remove(&photos_at());
    let said = r.remove_app("a", true).unwrap();
    assert!(!said.contains("stays"), "{said}");
    let w = f.0.borrow();
    assert!(!w.folders.keys().any(|p| p.contains("/a/")));
    assert_eq!(w.disk.libraries, Libraries::new());
}

/// A newer version may call the folder something else.
#[test]
fn once_a_library_it_stays_one() {
    let f = before();
    let mut a = photos('1');
    a["folders"]["photos"]["kind"] = json!("state");
    run(&f, &plan(&[("a", a), ("b", app("b", '1'))])).unwrap();
    f.runner().remove_app("a", true).unwrap();
    only_photos(&f, "renamed");
}

#[test]
fn what_is_a_library_is_on_disk_before_anything_else_is() {
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    let kept = before().0.borrow().disk.clone();
    assert!(kept.libraries.contains_key(&photos_at()));
    // The record cannot be written: that one already is.
    std::fs::create_dir_all(dir.join("state.json")).unwrap();
    save_at(&dir, &kept).unwrap_err();
    assert!(dir.join("libraries.json").exists());
    std::fs::remove_dir(dir.join("state.json")).unwrap();
    save_at(&dir, &kept).unwrap();
    assert_eq!(load(&dir), Ok(kept));
    // An agent from before finds no word of it in what it reads.
    for file in ["state.json", "copies.json"] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap_or_default();
        assert!(!text.contains("libraries"), "{file}");
    }
    std::fs::write(dir.join("libraries.json"), "{").unwrap();
    let why = load(&dir).unwrap_err();
    assert!(why.contains("nothing is touched"), "{why}");
    std::fs::remove_dir_all(dir).unwrap();
}
