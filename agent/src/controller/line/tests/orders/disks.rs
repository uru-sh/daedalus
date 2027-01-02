//! A disk picked at home for what people bring to an app goes with the app to
//! its computer, and stays picked.

use super::*;
use crate::list::Disks;
use daedalus_plan::document::Plan;

/// `on=ssd`: the disk picked there for its films.
pub(super) fn disks(words: &[&str]) -> Disks {
    let on = words.iter().find_map(|w| w.strip_prefix("on="));
    let on = on.map(|disk| ("films".into(), disk.into()));
    on.into_iter().collect()
}

/// `plan`, whose app has a folder for films.
pub(super) fn with_films(plan: &mut Plan, app: &str) {
    let its = plan.apps.get_mut(app).unwrap();
    let films = json!({"kind": "library", "owner": app, "user": 0});
    (its.folders).insert("films".into(), serde_json::from_value(films).unwrap());
    let mount = json!({"folder": "films", "target": "/films"});
    let web = its.runs.get_mut("web").unwrap();
    web.mounts.push(serde_json::from_value(mount).unwrap());
}

const FILMS: &str = "/mnt/films/uru-apps/notes/films";

/// And none was made on the computer's own disk.
fn only_there(node: &Side) -> bool {
    node.all(APPS)
        .last()
        .unwrap()
        .matches("/notes/films")
        .count()
        == 1
}

#[test]
fn a_disk_that_is_picked_goes_with_the_app_and_stays() {
    let (_world, mut home, a, mut node) = two("run-disk");
    let studio = on(&a, "studio");
    // One that is not there: nothing starts, and nothing is made elsewhere.
    home.tell(&format!("put notes {studio} on=ssd"));
    has(&home, "placed", "is not connected to this computer", 30);
    nothing_there(&node);

    node.tell("disk /mnt/films=ssd");
    home.tell(&format!("put notes {studio} on=ssd"));
    home.wait("placed", RUNS, 30);
    has(&node, APPS, FILMS, 5);
    assert!(only_there(&node));

    // Deleted with its data: what was brought stays, and is found again.
    home.tell("delete notes");
    home.wait("placed", "", 30);
    node.wait(APPS, &format!("runs  folders {FILMS} secrets  made 1"), 5);
    home.tell(&format!("put notes {studio} on=ssd"));
    home.wait("placed", RUNS, 30);
    has(&node, APPS, FILMS, 5);
    assert!(only_there(&node));
}
