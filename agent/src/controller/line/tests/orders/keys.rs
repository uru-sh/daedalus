//! An app that opens to whoever has its key goes to no computer that does not
//! know the word: 0.52.0 takes a list as today, and knows none.

use super::*;
use daedalus_plan::document::Plan;

pub(super) fn opened(plan: &mut Plan, app: &str) {
    let its = plan.apps.get_mut(app).unwrap();
    let address = its.addresses.keys().next().unwrap();
    let route = json!({"address": address, "name": "notes.example.org", "who": "keyed"});
    its.route = Some(serde_json::from_value(route).unwrap());
}

#[test]
fn an_app_open_to_a_key_goes_to_no_computer_that_does_not_know_keys() {
    let (world, mut home, a, node) = two("run-keyed");
    let studio = on(&a, "studio");
    let orders = || std::fs::read_to_string(world.dir.join("a/containers/orders.json"));
    let why = "does not know keys yet. Update Daedalus there, then start it again";

    // Before it says its version nothing is decided.
    home.tell(&format!("version {studio} unknown"));
    home.tell(&format!("put notes {studio} keyed"));
    has(&home, "placed", "did not say its version yet", 30);
    home.tell(&format!("version {studio} {NEW}"));
    has(&home, "placed", why, 40);
    has(&home, "placed", "notes Stuck", 1);
    assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
    assert!(!orders().unwrap_or_default().contains("notes"));

    // Another app does not wait behind it, and one that ran stays as it was.
    home.tell(&format!("put diary {studio}"));
    has(&home, "placed", "diary Runs data ;", 30);
    home.tell(&format!("put diary {studio} keyed"));
    has(
        &home,
        "placed",
        "diary Runs data diary opens to whoever",
        30,
    );
    assert!(!orders().unwrap().contains("notes.example.org"));

    // Updated, it takes both.
    home.tell(&format!("version {studio} {KEYS}"));
    home.tell(&format!("put notes {studio} keyed"));
    has(&home, "placed", "notes Runs data ;", 30);
    home.tell(&format!("put diary {studio} keyed"));
    has(&home, "placed", "diary Runs data ;", 30);
    assert!(orders().unwrap().contains("notes.example.org"));
}
