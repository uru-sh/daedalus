use super::*;
use crate::node::containers::tests::alone::notes;
use std::path::PathBuf;

fn at(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("list-before-{name}-{}", crate::util::mint_id()));
    std::fs::create_dir_all(dir.join("containers")).unwrap();
    dir
}

fn put(dir: &Path, name: &str, all: &Value) {
    std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
    std::fs::write(dir.join(name), all.to_string()).unwrap();
}

fn text(dir: &Path, name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(dir.join(name)).unwrap()).unwrap()
}

/// The plan of `app` as 0.51 writes it, with the order's number.
fn plan(app: &str, number: u64) -> Value {
    notes(app, "studio")
        .for_daedalus(Some("0.51.0"), number)
        .unwrap()
}

fn row(app: &str, order: Value, more: Value) -> Value {
    let mut row = json!({
        "name": app, "on": {"id": "c1", "key": Bytes32([1; 32]), "name": "studio"},
        "only": null, "runs": false, "data": false, "done": 0, "entered": [], "mark": "m",
        "order": order, "refused": null, "said": null,
    });
    for (k, v) in each(&more) {
        row[k] = v.clone();
    }
    row
}

/// What 0.51 wrote is what 0.51 reads again.
#[test]
fn the_record_of_the_home_goes_forward_and_back() {
    let dir = at("placed");
    let waits = json!({"number": 9, "sent": true, "put": plan("diary", 9), "delete": false,
        "values": {"key": "KEY=v"}});
    let goes = json!({"number": 8, "sent": false, "put": null, "delete": true, "values": {}});
    let was = json!({
        "notes": row("notes", Value::Null, json!({"runs": true, "data": true, "done": 5,
            "entered": ["key"], "said": "It runs."})),
        "diary": row("diary", waits, json!({"data": true})),
        "photos": row("photos", goes, json!({"runs": true, "data": true, "done": 4})),
        "clock": row("clock", Value::Null, json!({"refused": "No room.", "done": 0})),
        "kept": row("kept", Value::Null, json!({"data": true, "done": 3})),
    });
    put(&dir, PLACED, &was);
    files(&dir).unwrap();
    let new = text(&dir, PLACED);
    let of = |app: &str, what: &str| new[APPS][app][what].clone();
    assert_eq!(of("notes", "is"), "runs");
    assert_eq!(
        (of("diary", "wanted"), of("diary", "since")),
        (json!(true), json!(9))
    );
    assert_eq!(
        (of("photos", "wanted"), of("photos", "delete")),
        (json!(false), json!(true))
    );
    assert_eq!(
        (of("clock", "is"), of("kept", "is")),
        (json!("stuck"), json!("off"))
    );
    // Something waits, so the list is said, above each number there was.
    assert_eq!(new["lists"]["c1"], json!({"number": 10, "done": 0}));
    // Again changes nothing.
    files(&dir).unwrap();
    assert_eq!(text(&dir, PLACED), new);
    files_back(&dir).unwrap();
    let mut back = text(&dir, PLACED);
    for (_, row) in back.as_object_mut().unwrap() {
        if let Some(order) = row["order"].as_object_mut() {
            order.entry("values").or_insert(json!({}));
        }
    }
    let there = |all: &Value| {
        let mut all = all.clone();
        for (_, row) in all.as_object_mut().unwrap() {
            let row = row.as_object_mut().unwrap();
            row.retain(|_, v| !v.is_null());
            if let Some(Value::Object(order)) = row.get_mut("order") {
                order.retain(|_, v| !v.is_null());
            }
        }
        all
    };
    assert_eq!(there(&back), there(&was));
    files_back(&dir).unwrap();
    files(&dir).unwrap();
    let again = text(&dir, PLACED);
    assert_eq!(again[APPS]["diary"], new[APPS]["diary"]);
}

/// The apps of a home without NixOS: whose they are, and which are on.
#[test]
fn the_picks_of_a_home_become_rows_and_come_back() {
    let dir = at("picks");
    let ours = WERE_OURS[1];
    let was = json!({"managedBy": "x", "version": 1, "modules": {
        (ours): {"enabled": true}, "mine": {"enabled": true}, "notes": {"enabled": false},
        "new": {"enabled": true, "from": "daedalus"},
        "away": {"enabled": true},
    }});
    put(&dir, MODULES, &was);
    let done = json!({"runs": true, "data": true, "done": 5});
    put(
        &dir,
        PLACED,
        &json!({"away": row("away", Value::Null, done)}),
    );
    files(&dir).unwrap();
    assert!(!dir.join(MODULES).exists());
    let new = text(&dir, PLACED);
    let whose = json!({(ours): "daedalus", "mine": "own", "notes": "own", "new": "daedalus",
        "away": "own"});
    assert_eq!(new["whose"], whose);
    let first = |app: &str| new[APPS][app]["on"]["id"] == "first";
    assert!(first(ours) && first("mine") && first("new"));
    assert!(new[APPS]["notes"].is_null());
    // Another computer has it: it is not started here too.
    assert!(!first("away"));

    // Cut after the record and before the picks went.
    put(&dir, MODULES, &was);
    files(&dir).unwrap();
    assert_eq!(text(&dir, PLACED), new);

    files_back(&dir).unwrap();
    let picks = text(&dir, MODULES);
    let on = |app: &str| picks["modules"][app]["enabled"] == true;
    assert!(on(ours) && on("mine") && on("new") && !on("notes") && !on("away"));
    let placed = text(&dir, PLACED);
    assert_eq!(each(&placed).map(|(a, _)| a).collect::<Vec<_>>(), ["away"]);
    files(&dir).unwrap();
    assert_eq!(text(&dir, PLACED)["whose"], new["whose"]);
}

/// A record nobody can read says so to its reader, and the picks wait for it.
#[test]
fn a_record_that_cannot_be_read_is_left_alone() {
    let dir = at("unread");
    std::fs::write(dir.join(PLACED), "{").unwrap();
    std::fs::write(dir.join(ORDERS), "{").unwrap();
    put(
        &dir,
        MODULES,
        &json!({"modules": {"mine": {"enabled": true}}}),
    );
    files(&dir).unwrap();
    files_back(&dir).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join(PLACED)).unwrap(), "{");
    assert_eq!(std::fs::read_to_string(dir.join(ORDERS)).unwrap(), "{");
    assert!(dir.join(MODULES).exists());
    assert!(!at("none").join(PLACED).exists());
}

/// A computer of 0.51 in the middle of an order goes on with it.
#[test]
fn an_order_that_is_half_done_becomes_a_line_and_comes_back() {
    let dir = at("orders");
    let nothing: &[&str] = &[];
    let was = json!({
        "number": 7, "answer": null, (APPS): ["diary", "notes", "photos"],
        "runs": plan("diary", 3), "left": {"photos": 6},
        "doing": {"tries": 2, "brought": [["notes", "key"]], "carry": {
            "put": plan("notes", 7), "going": nothing, "delete": nothing, "fresh": ["notes"]}},
    });
    put(&dir, ORDERS, &was);
    files(&dir).unwrap();
    let new = text(&dir, ORDERS);
    assert_eq!(
        (&new["number"], &new["off"]),
        (&json!(7), &json!({"photos": 6}))
    );
    let line = |app: &str| new["lines"][app].clone();
    assert_eq!(
        (line("diary")["is"].clone(), line("photos")["is"].clone()),
        (json!("runs"), json!("off"))
    );
    let notes = line("notes");
    assert_eq!(
        (&notes["is"], &notes["tries"]),
        (&json!("coming"), &json!(2))
    );
    assert_eq!(
        (&notes["brought"], &notes["fresh"]),
        (&json!(["key"]), &json!(true))
    );
    files_back(&dir).unwrap();
    let mut back = text(&dir, ORDERS);
    back["runs"] = was["runs"].clone();
    assert_eq!(back, was);
}
