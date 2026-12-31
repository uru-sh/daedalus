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
        "held": false,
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
            "entered": ["key"], "held": true, "said": "It runs.",
            "answers": {"maps": false}})),
        "diary": row("diary", waits, json!({"data": true, "answers": {"maps": false}})),
        "photos": row("photos", goes, json!({"runs": true, "data": true, "done": 4})),
        "clock": row("clock", Value::Null, json!({"refused": "No room.", "done": 0})),
        "kept": row("kept", Value::Null, json!({"data": true, "done": 3})),
    });
    put(&dir, PLACED, &was);
    files(&dir).unwrap();
    let new = text(&dir, PLACED);
    let of = |app: &str, what: &str| new[APPS][app][what].clone();
    assert_eq!(of("notes", "is"), "runs");
    assert_eq!(of("notes", "held"), true);
    // What was answered goes along; of a choice that waits, with the choice.
    let no = json!({"maps": false});
    assert_eq!(
        (of("notes", "answers"), of("diary", "asked")),
        (no.clone(), no)
    );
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

/// An update of a home without NixOS that goes back does not lose what is on.
#[test]
fn a_home_that_a_computer_keeps_by_itself_keeps_its_record() {
    let dir = at("own");
    let all = json!({"version": VERSION, "lists": {}, "whose": {"mine": "own"},
        (APPS): {"mine": {"on": {"id": "first"}, "wanted": true, "is": "runs"}}});
    put(&dir, PLACED, &all);
    files_back(&dir).unwrap();
    files(&dir).unwrap();
    assert_eq!(text(&dir, PLACED), all);
}

/// A record nobody can read says so to its reader.
#[test]
fn a_record_that_cannot_be_read_is_left_alone() {
    let dir = at("unread");
    std::fs::write(dir.join(PLACED), "{").unwrap();
    std::fs::write(dir.join(ORDERS), "{").unwrap();
    files(&dir).unwrap();
    files_back(&dir).unwrap();
    assert_eq!(std::fs::read_to_string(dir.join(PLACED)).unwrap(), "{");
    assert_eq!(std::fs::read_to_string(dir.join(ORDERS)).unwrap(), "{");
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
