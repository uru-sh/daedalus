//! A home that came back from a copy, and a file that cannot be read.

use super::*;

/// The copy starts on another computer, beside the home it is from.
fn copied() -> Home {
    let mut h = home();
    good(&h.show("photos"));
    h.starts_again("another");
    h
}

#[test]
fn a_copy_comes_back_closed() {
    let h = copied();
    assert!(h.rows().is_empty());
    h.look();
    assert!(h.open().is_empty() && h.world().runs.is_empty());
    // And stays so at its next start.
    let mut h = h;
    h.starts_again("another");
    assert!(h.rows().is_empty() && h.all.all().unwrap().1[MINI].copied);
    // Where the computer cannot be told, it is a copy too.
    let h = home();
    good(&h.show("photos"));
    let again = Addresses::open(&h.dir, Err("no number".into()));
    assert!(again.all().unwrap().0.is_empty());
}

#[test]
fn a_copy_shows_what_would_go_and_asks_first() {
    let h = copied();
    let before = h.at.stands();
    let job = h.show("notes");
    let takes = job.copy.clone().unwrap();
    assert_eq!(takes, ["photos.example.com"]);
    assert!(h.rows().is_empty() && h.at.stands() == before);
    assert!(matches!(h.all.sign.stands().0, SignedIn::In(_)));
    // Not by taking away what is closed either.
    assert!(h.sweep(MINI).copy.is_some());
    assert_eq!(h.at.stands(), before);
    // The same name takes nothing away, and is asked all the same: both homes
    // would run that tunnel.
    assert_eq!(h.show("photos").copy, Some(vec![]));
}

#[test]
fn if_the_first_home_lives_its_names_stay() {
    let h = copied();
    let before = h.at.stands();
    h.show("notes");
    h.all.copy_is(true).unwrap();
    good(&h.show("notes"));
    let (names, tunnels) = h.at.stands();
    assert_eq!(names, ["notes.example.com", "photos.example.com"]);
    assert!(tunnels.len() == 2 && tunnels.contains(&before.1[0]));
    h.all.close(&h, "notes").unwrap();
    good(&h.sweep(MINI));
    assert_eq!(h.at.stands(), before);
}

#[test]
fn if_the_first_home_is_gone_this_one_goes_on() {
    let h = copied();
    h.show("notes");
    h.all.copy_is(false).unwrap();
    good(&h.show("notes"));
    let (names, tunnels) = h.at.stands();
    assert_eq!(
        (names, tunnels.len()),
        (vec!["notes.example.com".to_string()], 1)
    );
}

#[test]
fn what_cannot_be_read_is_not_acted_on() {
    let mut h = home();
    good(&h.show("photos"));
    std::fs::write(h.dir.join(FILE), "{").unwrap();
    h.starts_again("this");
    h.world().asked.clear();
    h.look();
    let asked = h.world().asked.clone();
    assert!(asked.iter().all(|a| a.ends_with(" look")), "{asked:?}");
    let show = Show {
        app: "notes".into(),
        computer: MINI.into(),
        label: "notes".into(),
        domain: "example.com".into(),
    };
    h.signs_in();
    assert!(h.all.show(&show).is_err());
    assert_eq!(h.file(), "{");
}
