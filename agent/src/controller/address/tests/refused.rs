//! What is refused or given up, and what a closed address still is.

use super::*;

fn at(app: &str, label: &str, domain: &str) -> Show {
    Show {
        app: app.into(),
        computer: MINI.into(),
        label: label.into(),
        domain: domain.into(),
    }
}

/// A name with two dots has no certificate at Cloudflare.
#[test]
fn a_name_is_one_word() {
    let h = home();
    h.signs_in();
    for wrong in ["", "my.photos", "Photos", "-photos", "my photos"] {
        let no = h.all.show(&at("photos", wrong, "example.com")).err();
        assert!(no.is_some_and(|no| no.contains("no dot")), "{wrong}");
    }
    assert!(h.all.job().is_none());
}

#[test]
fn one_address_is_changed_at_a_time() {
    let h = home();
    h.signs_in();
    let first = h.all.show(&at("photos", "photos", "example.com")).unwrap();
    let no = h.all.show(&at("notes", "notes", "example.com")).err();
    assert!(no.unwrap().contains("Wait until that is done"));
    first(&h.all, &h);
    good(&h.all.job().unwrap());
    good(&h.show("notes"));
}

#[test]
fn a_computer_is_reached_by_one_account() {
    let h = home();
    let other = serde_json::json!({"id": "c".repeat(32), "name": "example.net",
        "status": "active", "account": {"id": "d".repeat(32), "name": "The Club"}});
    h.at.state.lock().unwrap().zones.push(other);
    good(&h.show("photos"));
    let before = h.at.stands();
    h.signs_in();
    let run = h.all.show(&at("notes", "notes", "example.net")).unwrap();
    run(&h.all, &h);
    let why = h.all.job().unwrap().error.unwrap();
    assert!(
        why.contains("Somebody") && why.contains("The Club"),
        "{why}"
    );
    assert_eq!(h.at.stands(), before);
    assert_eq!(h.rows().len(), 1);
}

#[test]
fn a_home_that_stops_waits_for_nobody() {
    let h = home();
    h.world().deaf = true;
    let stop = Shutdown::new();
    h.all.stop.set(stop.clone()).ok().unwrap();
    stop.stop();
    let job = h.show("photos");
    assert_eq!(job.error.as_deref(), Some("Your home stopped meanwhile."));
    assert!(h.open().is_empty());
}

/// Its plan names it, so its key is the same when it is opened again.
#[test]
fn a_closed_name_is_the_app_s_until_it_is_gone() {
    let h = home();
    good(&h.show("photos"));
    h.all.close(&h, "photos").unwrap();
    let its = h.all.of("photos", MINI).map(|o| o.name);
    assert_eq!(its.as_deref(), Some("photos.example.com"));
    assert_eq!(h.all.of("photos", DESK), None);
    good(&h.sweep(MINI));
    assert_eq!(h.all.of("photos", MINI), None);
}
