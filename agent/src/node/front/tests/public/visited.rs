//! What the home hears of the addresses here, and what it may ask of them.

use super::*;
use crate::address::{Ask, Here};
use crate::node::address::answer;

fn here(o: &Open, app: &str) -> Here {
    let all = o.front.addresses();
    all.into_iter().find(|h| h.app == app).unwrap()
}

#[test]
fn a_visit_is_somebody_with_the_key_and_nobody_else() {
    let o = open();
    o.refuses("no key", &o.send(&from(NAME, "GET /", "")));
    assert_eq!(here(&o, "photos").last, None);
    o.takes("the key", &o.get("/", ""));
    let now = crate::time::now_unix().unwrap();
    let last = here(&o, "photos").last.unwrap();
    assert!(now.abs_diff(last) < 5, "{last}");
    assert_eq!(here(&o, "notes").last, None);
    // It is there after a restart, and the address is still the same one.
    let again = front(Some(ME), vec![keyed("photos", &o.photos)]);
    again.open(o.dir.join("front.json"));
    assert_eq!(again.addresses()[0].last, Some(last));
    assert_eq!(again.key("photos").as_ref(), Some(&o.key));
    // And goes with the key, here under a new name.
    o.front
        .named(&[("photos".to_string(), "pics.example.org".to_string())].into());
    assert!(o.front.now.lock_ok().kept.visited.is_empty());
}

#[test]
fn a_page_of_many_requests_is_written_down_once() {
    let o = open();
    let mut now = o.front.now.lock_ok();
    assert!(now.visited("photos", 1_000));
    assert!(!now.visited("photos", 1_030));
    assert!(now.visited("photos", 1_060));
    // The clock was put right.
    assert!(now.visited("photos", 500));
}

#[test]
fn the_home_opens_closes_and_is_told_what_stands() {
    let o = open();
    let ask = |ask| answer(&o.front, &ask);
    let app = || "notes".to_string();
    assert!(!here(&o, "notes").open);
    let key = ask(Ask::Open { app: app() }).key.unwrap();
    assert_eq!(ask(Ask::Key { app: app() }).key, Some(key.clone()));
    let new = ask(Ask::NewKey { app: app() });
    assert!(new.key.is_some_and(|k| k != key));
    let said = ask(Ask::Look);
    let notes = said.apps.iter().find(|h| h.app == "notes").unwrap();
    assert!(notes.open && said.key.is_none() && said.no.is_none());
    assert_eq!(notes.name.as_deref(), Some("notes.example.org"));
    let said = ask(Ask::Close { app: app() });
    assert!(said.no.is_none() && said.apps.iter().any(|h| h.app == "notes" && !h.open));
    // Why not, in words, and never a key beside it.
    let said = ask(Ask::Open {
        app: "books".into(),
    });
    assert!(said.no.is_some() && said.key.is_none());
}
