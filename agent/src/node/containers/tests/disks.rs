//! A library on another disk of this computer (disks.rs).

use super::goes::order;
use super::*;

const AT: &str = "/mnt/films/uru-apps/a/photos";
/// What the machine of maps does with its disks.
pub(super) fn all(f: &Fake) -> Vec<Disk> {
    let w = f.0.borrow();
    let one = |(at, id): (&String, &String)| {
        let (free, size) = w.rooms.get(at).copied().unwrap_or(PLENTY);
        let name = at.rsplit('/').next().unwrap().to_string();
        let why = w.unfit.get(at).cloned();
        let (id, at) = (id.clone(), at.clone());
        Disk {
            id,
            name,
            at,
            free,
            size,
            why,
        }
    };
    w.disks.iter().map(one).collect()
}

pub(super) fn make(f: &Fake, at: &str, ids: (u32, u32)) -> Result<(), String> {
    f.step(|w| {
        if w.data.by.get(at).is_some_and(|by| !by.is_empty()) {
            return Err(format!("there are files in {at} already"));
        }
        w.folders.insert(at.into(), format!("{}:{}", ids.0, ids.1));
        Ok(())
    })
}

pub(super) fn unmake(f: &Fake, at: &str) {
    f.step(|w| {
        if w.data.by.get(at).is_none_or(|by| by.is_empty()) {
            w.folders.remove(at);
        }
    });
}

fn own() -> String {
    kept_at("a", "photos")
}

fn photos(image: char) -> Value {
    let mut a = locked("a", image);
    a["folders"]["photos"] = json!({"kind": "library", "owner": "a", "user": 7, "group": 8});
    let mount = json!({"folder": "photos", "target": "/photos"});
    let mounts = a.pointer_mut("/runs/web/mounts").unwrap();
    mounts.as_array_mut().unwrap().push(mount);
    a
}

/// A computer with a second disk, and `b` on it.
pub(super) fn with_disk() -> Fake {
    let f = Fake::new();
    (f.0.borrow_mut().disks).insert("/mnt/films".into(), "films-1".into());
    run(&f, &plan(&[("b", app("b", '1'))])).unwrap();
    f
}

/// `a` put here by the home, which never was, its photos on `disk`.
pub(super) fn put(image: char, disk: &str) -> Carry {
    let mut c = order(plan(&[("a", photos(image))]), &[], &[]);
    c.fresh = ["a".to_string()].into();
    let photos = BTreeMap::from([("photos".to_string(), disk.to_string())]);
    c.disks = BTreeMap::from([("a".to_string(), photos)]);
    c
}

pub(super) fn carry(f: &Fake, c: &Carry) -> Result<(), String> {
    f.runner().carry(c)
}

fn report(f: &Fake) -> ContainersReport {
    super::super::report(&mut f.runner(), None)
}

#[test]
fn a_library_goes_on_the_disk_picked_for_it_wherever_the_power_goes() {
    let put_it = |f: &Fake| carry(f, &put('1', "films-1")).unwrap();
    cut_everywhere(&with_disk, &put_it, &|f, at| {
        put_it(f);
        let w = f.0.borrow();
        // As the apps' user's own IDs, which the folder is made with.
        assert_eq!(w.folders[AT], "907:908", "{at}");
        assert_eq!(w.data.by[AT], "1", "{at}");
        assert!(!w.folders.contains_key(&own()), "{at}");
        let place = &w.places["a"]["photos"];
        assert_eq!(
            (place.at.as_str(), place.disk.as_deref()),
            (AT, Some("films-1"))
        );
        // What it keeps for itself is where a copy can be made.
        assert!(w.folders.contains_key(&kept_at("a", "data")), "{at}");
        drop(w);
        assert_eq!(f.running().len(), 2, "{at}");
    });
}

#[test]
fn with_its_disk_away_it_waits_and_writes_nowhere() {
    let f = with_disk();
    carry(&f, &put('1', "films-1")).unwrap();
    f.0.borrow_mut().disks.clear();
    let mut r = f.runner();
    r.keep().unwrap();
    assert_eq!(f.running().len(), 1, "b runs on");
    assert!(r.waiting["a"].starts_with("Waiting for the disk with"));
    let seen = &report(&f).libraries[0];
    assert!(seen.away && seen.runs && seen.free.is_none());
    assert_eq!(seen.disk.as_deref(), Some("films-1"));
    // Asked again it is not made on this computer's own disk either.
    carry(&f, &put('1', "films-1")).unwrap();
    assert!(!f.0.borrow().folders.contains_key(&own()));
    // Another disk in its place is not it.
    (f.0.borrow_mut().disks).insert("/mnt/films".into(), "other".into());
    r.keep().unwrap();
    assert_eq!(f.running().len(), 1);
    (f.0.borrow_mut().disks).insert("/mnt/films".into(), "films-1".into());
    r.keep().unwrap();
    assert_eq!(f.running().len(), 2, "by itself");
    assert_eq!(f.0.borrow().data.by[AT], "1");
    // The disk is there, and the folder is gone from it: nobody makes another.
    f.0.borrow_mut().folders.remove(AT);
    r.keep().unwrap();
    carry(&f, &put('1', "films-1")).unwrap();
    assert_eq!(f.running().len(), 1);
    assert!(!f.0.borrow().folders.contains_key(AT));
}

#[test]
fn what_cannot_be_is_refused_with_its_reason_and_leaves_nothing() {
    let no = |how: &dyn Fn(&Fake, &mut Carry), says: &str| {
        let f = with_disk();
        let mut c = put('1', "films-1");
        how(&f, &mut c);
        let before = f.0.borrow().folders.clone();
        let why = carry(&f, &c).unwrap_err();
        assert!(why.contains(says), "{why}");
        let w = f.0.borrow();
        assert_eq!(w.folders, before, "{says}");
        assert!(w.places.is_empty() && w.disk.libraries.is_empty(), "{says}");
        assert_eq!(f.running().len(), 1, "{says}");
    };
    no(
        &|_, c| *c = put('1', "another"),
        "is not connected to this computer",
    );
    no(
        &|_, c| {
            let its = c.disks.get_mut("a").unwrap();
            its.clear();
            its.insert("data".into(), "films-1".into());
        },
        "is not something people bring to it",
    );
    no(
        &|f, _| {
            let room = (3 * checks::GB, 500 * checks::GB);
            f.0.borrow_mut().rooms.insert("/mnt/films".into(), room);
        },
        "It is nearly full: 3 GB are left on it.",
    );
    no(
        &|f, _| {
            (f.0.borrow_mut().unfit).insert("/mnt/films".into(), "It is read only.".into());
        },
        "cannot use the disk films. It is read only.",
    );
    no(
        &|f, _| {
            let mut w = f.0.borrow_mut();
            w.folders.insert(AT.into(), "0:0".into());
            w.data.by.insert(AT.into(), "x".into());
        },
        "there are files in /mnt/films/uru-apps/a/photos already",
    );
    no(
        &|f, _| f.0.borrow_mut().one_disk = true,
        "Another disk cannot be used.",
    );
    // One that does not start takes back what was made for it.
    no(
        &|f, _| {
            f.0.borrow_mut().foreign.insert(image('1'));
        },
        "is built for linux/riscv64",
    );
}

#[test]
fn what_people_brought_is_never_moved() {
    // On the apps' own disk, with the app on and off.
    let f = with_disk();
    let mut c = put('1', "films-1");
    c.disks.clear();
    carry(&f, &c).unwrap();
    let why = carry(&f, &put('1', "films-1")).unwrap_err();
    assert!(why.contains("cannot move it to another disk yet"), "{why}");
    f.runner().remove_app("a", true).unwrap();
    let why = carry(&f, &put('1', "films-1")).unwrap_err();
    assert!(why.contains("cannot move it to another disk yet"), "{why}");
    assert_eq!(f.0.borrow().data.by[&own()], "1");
    // With nothing in it there is nothing to move.
    f.0.borrow_mut().data.by.remove(&own());
    carry(&f, &put('1', "films-1")).unwrap();
    assert!(!f.0.borrow().folders.contains_key(&own()));
    assert_eq!(f.0.borrow().data.by[AT], "1");
    // From one disk to another neither; and it is found again where it is,
    // named or not.
    (f.0.borrow_mut().disks).insert("/mnt/new".into(), "new-1".into());
    f.runner().remove_app("a", true).unwrap();
    assert_eq!(f.0.borrow().data.by[AT], "1", "its data went, and no photo");
    let why = carry(&f, &put('1', "new-1")).unwrap_err();
    assert!(why.contains("cannot move it to another disk yet"), "{why}");
    let mut c = put('1', "films-1");
    c.disks.clear();
    carry(&f, &c).unwrap();
    assert!(!f.0.borrow().folders.contains_key(&own()));
    carry(&f, &put('1', "films-1")).unwrap();
    assert_eq!(f.running().len(), 2);
}

#[test]
fn an_app_that_runs_keeps_its_folder_though_nothing_is_in_it() {
    let f = with_disk();
    let mut c = put('1', "films-1");
    c.disks.clear();
    carry(&f, &c).unwrap();
    f.0.borrow_mut().data.by.remove(&own());
    let why = carry(&f, &put('1', "films-1")).unwrap_err();
    assert!(why.contains("cannot move it to another disk yet"), "{why}");
    assert!(f.0.borrow().folders.contains_key(&own()));
    assert_eq!(f.running().len(), 2);
}

#[test]
fn the_home_hears_of_every_disk_and_of_what_people_brought() {
    let f = with_disk();
    carry(&f, &put('1', "films-1")).unwrap();
    (f.0.borrow_mut().disks).insert("/mnt/camera".into(), "cam-1".into());
    (f.0.borrow_mut().unfit).insert("/mnt/camera".into(), "It is read only.".into());
    (f.0.borrow_mut().rooms).insert("/mnt/films".into(), (14 * checks::GB + 5, 500 * checks::GB));
    (f.0.borrow_mut().rooms).insert("/mnt/camera".into(), (1, 32 * checks::GB));
    let said = report(&f);
    assert_eq!(said.problem, None, "nothing is stopped for it");
    let disks = said.disks.unwrap();
    let all: Vec<_> = disks.iter().map(|d| (d.id.as_deref(), d.room)).collect();
    use checks::Room::{Enough, Last, Low};
    assert_eq!(
        all,
        [
            (None, Enough),
            (Some("cam-1"), Last),
            (Some("films-1"), Low)
        ]
    );
    assert_eq!(disks[0].why, None);
    assert_eq!(disks[1].why.as_deref(), Some("It is read only."));
    assert_eq!(disks[1].says, None, "nobody's worry here");
    assert_eq!(
        disks[2].says.as_deref(),
        Some("films has 14 GB left on this disk.")
    );
    assert_eq!(
        disks[2].free,
        14 * checks::GB,
        "no number that always moves"
    );
    let [photos] = &said.libraries[..] else {
        panic!("{:?}", said.libraries)
    };
    assert_eq!(photos.place, format!("in {AT}"));
    assert_eq!(photos.room, Low);
    let says = photos.says.as_deref().unwrap();
    assert!(says.ends_with(" has 14 GB left on this disk."), "{says}");
    // Gone with its data: what stayed is still told, with where it is.
    f.runner().remove_app("a", true).unwrap();
    let said = report(&f);
    assert!(said.kept.is_empty());
    let left = &said.libraries[0];
    assert!(left.left && !left.runs && left.place == photos.place);
    // An older agent says nothing of either, and that is no "none".
    let mut old = json!(ContainersReport::default());
    for word in ["disks", "libraries"] {
        old.as_object_mut().unwrap().remove(word).unwrap();
    }
    let old: ContainersReport = serde_json::from_value(old).unwrap();
    assert_eq!((old.disks, old.libraries), (None, vec![]));
}

/// What the pages are made with is what a computer says.
#[test]
fn the_sample_answers_are_real_ones() {
    let text = include_str!("../../../service/web/fixtures/where-files-go.json");
    let all: BTreeMap<String, Value> = serde_json::from_str(text).unwrap();
    for (of, said) in all {
        let disks: Option<Vec<AppsDisk>> = serde_json::from_value(said["disks"].clone()).unwrap();
        let its: Vec<AppLibrary> = serde_json::from_value(said["libraries"].clone()).unwrap();
        assert_eq!(json!({"disks": disks, "libraries": its}), said, "{of}");
        for d in disks.iter().flatten().filter(|d| d.id.is_none()) {
            assert_eq!(*d, AppsDisk::own(&d.name, (d.free, d.size)), "{of}");
        }
        for l in its.iter().filter(|l| !l.away) {
            let has = format!("{} has", l.name);
            assert_eq!(l.says, l.room.said(&has, l.free.unwrap()), "{of}");
        }
    }
}

/// The disk a folder was recorded on, there, away, and another one in its
/// place: its app waits and says so, and nobody else notices.
#[test]
fn an_app_waits_for_the_disk_its_folder_is_on() {
    let f = Fake::new();
    let films = "/mnt/films/seen";
    let disk = |id: &str, there: bool| {
        let mut w = f.0.borrow_mut();
        w.disks.insert("/".into(), "system".into());
        w.disks.remove("/mnt/films");
        w.folders.remove(films);
        if !id.is_empty() {
            w.disks.insert("/mnt/films".into(), id.into());
        }
        if there {
            w.folders.insert(films.into(), "alice".into());
        }
    };
    let mut a = app("a", 'a');
    a["folders"]["films"] = json!({"kind": "library", "owner": "person:alice"});
    a["runs"]["web"]["mounts"] = json!([{"folder": "films", "target": "/films"}]);
    a["without"] = json!({"mail": "It sends nothing."});
    // Lent, by the same place.
    let mut c = app("c", 'c');
    c["folders"]["data"] = json!({"kind": "state", "owner": "b"});
    let p = plan(&[("a", a), ("b", app("b", 'b')), ("c", c)]);
    disk("films-1", true);
    f.runner().place("a", "films", Some(films)).unwrap();
    assert_eq!(
        f.0.borrow().places["a"]["films"].disk.as_deref(),
        Some("films-1")
    );
    run(&f, &p).unwrap();
    let args = f.running()["daedalus-a.web"].1.clone();
    for has in [
        "--restart=no",
        "--mount=type=bind,source=/mnt/films/seen,destination=/films",
    ] {
        assert!(args.iter().any(|x| x == has), "{has} in {args:?}");
    }
    let (lent, own) = (f.born("daedalus-c.web"), f.born("daedalus-b.web"));
    let args = f.running()["daedalus-c.web"].1.clone();
    let mount = &format!(
        "--mount=type=bind,source={},destination=/data",
        kept_at("b", "data")
    );
    assert!(args.iter().any(|x| x == mount), "{args:?}");

    let waits = |words: &str| {
        let mut r = f.runner();
        r.keep().unwrap();
        assert!(!f.running().contains_key("daedalus-a.web"), "{words}");
        assert!(r.waiting["a"].starts_with(words), "{:?}", r.waiting);
        assert_eq!(r.waiting.len(), 1);
        let seen = super::report(&mut r, None);
        assert_eq!(seen.apps[0].waiting.as_ref(), Some(&r.waiting["a"]));
        assert!(!seen.well());
        let says = format!("{} runs without mail. It sends nothing.", seen.apps[0].name);
        assert_eq!(seen.apps[0].without, [says]);
    };
    // Away, with the folder's name left on the disk below; and another disk.
    disk("", true);
    waits("Waiting for the disk with /mnt/films/seen. Connect it");
    disk("", false);
    waits("Waiting for the disk with /mnt/films/seen. Connect it");
    disk("other", true);
    waits("Waiting for the disk with /mnt/films/seen. Connect it");
    disk("films-1", false);
    waits("The disk is here, but the folder /mnt/films/seen is not on it.");
    // Nothing was made in its place, and a plan given now is not refused.
    assert!(!f.0.borrow().folders.contains_key(films));
    let mut next = p.clone();
    next.apps.get_mut("a").unwrap().name = "A".into();
    run(&f, &next).unwrap();
    assert!(!f.running().contains_key("daedalus-a.web"));

    disk("films-1", true);
    let mut r = f.runner();
    r.keep().unwrap();
    assert!(r.waiting.is_empty());
    assert!(f.running().contains_key("daedalus-a.web"));
    assert_eq!(f.0.borrow().folders[films], "alice");
    assert_eq!(f.born("daedalus-c.web"), lent);
    assert_eq!(f.born("daedalus-b.web"), own);
    // Off takes the containers, never the folder or where it is.
    r.off().unwrap();
    assert_eq!(f.0.borrow().folders[films], "alice");
    assert_eq!(f.0.borrow().places["a"]["films"].at, films);
}
