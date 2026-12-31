//! The ninth of ../public.rs again: a visit ends with its reason, and an address
//! goes with its app.

use std::collections::BTreeMap;

use super::stays::{ends, going_on, wait};
use super::*;

/// What the plan says of Photos, to those who come and to what is kept.
fn plan(o: &Open, name: Option<&str>) {
    let names = name.map(|n| ("photos".to_string(), n.to_string()));
    o.front
        .named(&names.into_iter().collect::<BTreeMap<_, _>>());
}

fn as_named(o: &Open, name: &str) -> App {
    App {
        public: Some(name.into()),
        ..keyed("photos", &o.photos)
    }
}

#[test]
fn a_visit_ends_when_the_plan_opens_the_app_no_longer() {
    let o = open();
    let both = || vec![keyed("photos", &o.photos), keyed("notes", &o.notes)];
    for (what, apps) in [
        ("removed", vec![keyed("notes", &o.notes)]),
        ("devices only", vec![installed("photos", &o.photos)]),
        // As the plan never says it, and must not count if it does.
        (
            "devices only, with a name",
            vec![App {
                who: Who::Devices,
                ..keyed("photos", &o.photos)
            }],
        ),
        ("another name", vec![as_named(&o, "pics.example.org")]),
    ] {
        o.front.here(both());
        let visits = going_on(&o);
        // The same said again, and another app's change, end nothing.
        o.front.here(both());
        o.front.here(vec![keyed("photos", &o.photos)]);
        o.front.open_address("notes").unwrap_err();
        assert_eq!(o.front.now.lock_ok().guests.len(), 2, "{what}");
        o.front.here(apps);
        assert!(o.front.now.lock_ok().guests.is_empty(), "{what}");
        ends(visits);
    }
}

#[test]
fn a_visit_ends_with_the_front() {
    let o = open();
    let visits = going_on(&o);
    o.front.stop();
    ends(visits);
    o.refuses("over", &o.get("/", ""));
}

/// As the agent runs it: its loop ends when the agent is told to.
#[test]
fn the_loop_of_the_front_ends_them() {
    use crate::core::{role::Role, shared::Shared};
    let o = open();
    let stop = crate::util::Shutdown::new();
    let mut shared = Shared::new(
        Role::plain(),
        Default::default(),
        Default::default(),
        Default::default(),
        stop.clone(),
    );
    shared.front = o.front.clone();
    let (told, dir) = (stop.clone(), o.dir.clone());
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let runs = std::thread::spawn(move || run::run_at(&shared, port, &dir, told));
    let now = || o.front.now.lock_ok();
    wait("port", 1, || now().port.is_some().into());
    // What could not be kept is, at its next look.
    now().waits = true;
    wait("waits", 0, || now().waits.into());
    let visits = going_on(&o);
    stop.stop();
    ends(visits);
    runs.join().unwrap();
}

#[test]
fn an_address_goes_with_its_app() {
    let mut o = open();
    let kept = |o: &Open| std::fs::read_to_string(o.dir.join("front.json")).unwrap();
    let here = |o: &Open| o.front.here(vec![keyed("photos", &o.photos)]);
    // Not known for a moment, as when it has no port: it is only not to be had.
    o.front.here(vec![]);
    o.refuses("not there", &o.get("/", ""));
    here(&o);
    plan(&o, Some(NAME));
    o.takes("there again", &o.get("/", ""));
    for (what, name) in [
        ("removed or devices only", None),
        ("renamed", Some("pics.example.org")),
    ] {
        let cookie = format!("Cookie: {}\r\n", o.cookie());
        let visits = going_on(&o);
        plan(&o, name);
        ends(visits);
        assert_eq!(o.front.key("photos"), None, "{what}");
        assert!(!kept(&o).contains(&o.key), "{what}");
        // Put back, under the very name it had.
        here(&o);
        plan(&o, Some(NAME));
        o.refuses(what, &o.get("/", ""));
        o.refuses(what, &o.send(&from(NAME, "GET /", &cookie)));
        let key = o.front.open_address("photos").unwrap();
        o.refuses("the old key", &o.get("/", ""));
        assert_ne!(key, std::mem::replace(&mut o.key, key.clone()));
        o.takes("opened again", &o.get("/", ""));
    }
}

/// The agent was cut while the app left: at its next start the file is read,
/// and then the plan. The other way round the key would still be there.
#[test]
fn an_app_that_left_before_a_cut_is_forgotten_at_the_start() {
    let o = open();
    let starts = front(Some(ME), vec![]);
    starts.open(o.dir.join(FILE));
    starts.named(&BTreeMap::new());
    assert_eq!(starts.key("photos"), None);
    starts.here(vec![keyed("photos", &o.photos)]);
    starts.named(&[("photos".into(), NAME.into())].into());
    let put_back = send(&starts, &from(NAME, "GET /", &o.with()));
    o.refuses("put back", &put_back);
    // As the service starts them.
    let service = include_str!("../../../../service/mod.rs");
    let at = |what: &str| service.find(what).unwrap();
    assert!(at("node::front::FILE") < at("node::containers::run_loop"));
}

/// The disk is full: its folder is not there.

#[test]
fn on_a_full_disk_closed_is_closed_and_the_old_key_is_the_key() {
    let o = open();
    let away = o.dir.with_extension("away");
    let full = |yes: bool| match yes {
        true => std::fs::rename(&o.dir, &away).unwrap(),
        false => std::fs::rename(&away, &o.dir).unwrap(),
    };
    let visits = going_on(&o);
    full(true);
    let why = o.front.new_key("photos").unwrap_err();
    assert!(
        why.starts_with("there is no new key") && why.contains("the old key still works"),
        "{why}"
    );
    assert_eq!(o.front.key("photos").as_ref(), Some(&o.key));
    assert_eq!(o.front.now.lock_ok().guests.len(), 2);
    o.takes("the old key", &o.get("/", ""));
    let why = o.front.open_address("notes").unwrap_err();
    assert!(why.starts_with("it was not opened") && o.front.key("notes").is_none());

    let why = o.front.close_address("photos").unwrap_err();
    assert!(
        why.starts_with("it is closed") && why.contains("starts again"),
        "{why}"
    );
    ends(visits);
    o.refuses("closed", &o.get("/", ""));
    o.front.keep_what_waits();
    full(false);
    let again = || {
        let f = front(Some(ME), vec![keyed("photos", &o.photos)]);
        f.open(o.dir.join("front.json"));
        send(&f, &from(NAME, "GET /", &o.with())).number
    };
    // As the error says; and once there is room it is kept, by itself.
    assert_eq!(again(), 200);
    o.photos.asked.recv().unwrap();
    o.front.keep_what_waits();
    assert_eq!(again(), 403);
}

#[test]
fn a_cookie_is_not_made_longer_without_the_key() {
    let o = open();
    let cookie = format!("Cookie: {}\r\n", o.cookie());
    o.refuses("a wrong key", &o.types("wrong", &cookie));
    assert_eq!(o.types(&o.key, &cookie).number, 303);
}
