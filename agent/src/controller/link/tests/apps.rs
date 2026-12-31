//! What a computer says of its apps, on the pages of the home.

use super::*;
use crate::controller::home::apps::own;
use crate::controller::homes::{plainly, Homes};
use crate::controller::placed::{Computer, Places, FILE};
use daedalus_core::meeting::signed::Bytes32;
use serde_json::json;

/// An app that ran out of memory says so on both lists: of the other
/// computers' apps, and of the home's own.
#[test]
fn why_an_app_stopped_is_on_the_pages_of_the_home() {
    let ctl = controller(fast());
    let nid = id(77);
    approve(&ctl.registry, &nid, Default::default());
    let shared = node_shared();
    let dir = scratch("why-placed");
    let open = || Places::open(&dir, Homes::new(&dir, plainly), |_| Ok(None));
    let offered = own(&shared, &open()).unwrap().apps;
    // None in a tree whose folders were taken out.
    let Some(app) = offered.first().map(|a| a.id.clone()) else {
        return;
    };
    let why = "It ran out of memory and was started again.";
    let its = json!({
        "id": app, "name": app, "waiting": null, "stopped": why, "addresses": [],
        "runs": [{ "name": "web", "image": "x", "running": true }],
    });
    shared
        .containers
        .publish(crate::node::containers::ContainersReport {
            on: true,
            apps: vec![serde_json::from_value(its).unwrap()],
            ..Default::default()
        });

    let here = own(&shared, &open()).unwrap().apps;
    let here = here.iter().find(|a| a.id == app).unwrap();
    assert_eq!(
        here.says.last().map(String::as_str),
        why.strip_suffix('.'),
        "a page puts the dot itself"
    );

    let on = Computer {
        id: nid.node_id(),
        key: Bytes32(*nid.public_key().as_bytes()),
        name: "studio".into(),
    };
    let row = json!({"name": app, "on": on, "wanted": true, "since": 1, "done": 1, "is": "runs"});
    let kept = json!({"version": 2, "lists": {}, "whose": {}, "apps": { &app: row }});
    std::fs::write(dir.join(FILE), kept.to_string()).unwrap();
    let placed = open();
    let said = || placed.all(&ctl.registry).unwrap()[0].next.clone();
    assert_eq!(said(), None);
    let node = spawn_node(target(&ctl, pin_of(&ctl.id)), nid, shared, "why");
    wait_for("the reason", 5, || said().as_deref() == Some(why));
    node.stop();
    std::fs::remove_dir_all(dir).unwrap();
}
