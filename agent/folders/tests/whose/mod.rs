//! Whose a name is when Daedalus and the home both have a folder for it.

use super::kit::{app, notes, own, read, said, with};
use daedalus_folders::{From, Index, Root, Tree};
use serde_json::{json, Value};

const DESK: &str = r#"{"version": 5, "id": "desk", "name": "Desk", "about": "What is on the desk.",
  "category": "work", "order": ["notes"]}"#;

/// A home of ours with one app, and what the home has itself.
pub fn home_with(ours: (&str, Tree), own: &[(&str, Tree)], written: &[(&str, From)]) -> Index {
    let root = |from, folders: &[(&str, Tree)]| {
        let files = folders.iter().flat_map(|(folder, tree)| {
            let files = tree.iter();
            files.map(move |(f, b)| (format!("{folder}/{f}"), b.clone()))
        });
        Root::packed(from, files.collect())
    };
    let written = written.iter().map(|(id, from)| (id.to_string(), *from));
    daedalus_folders::home_of(
        Root::others(&Default::default()),
        root(From::Daedalus, &[ours]),
        vec![root(From::Own, own)],
        &written.collect(),
    )
}

/// A name belongs to who had it first in the home, and nobody takes the place
/// of another in silence.
#[test]
fn what_a_home_wrote_down_as_its_own_stays_its_own() {
    let named = |id: &str| with(notes(), "app.json", "/id", json!(id));
    let ours = || ("notes", notes());
    let told = |index: &Index| -> Vec<_> { index.problems.iter().map(|p| p.from).collect() };
    // Nothing is written down: ours has it, and theirs is told.
    let index = home_with(ours(), &[ours()], &[]);
    assert_eq!(index.apps["notes"].from, From::Daedalus);
    assert_eq!(told(&index), [From::Own]);
    // It was theirs before ours came, also in a group.
    let mut desk = Tree::from([
        ("group.json".into(), DESK.into()),
        ("icon.svg".into(), notes()["icon.svg"].clone()),
    ]);
    desk.extend(notes().into_iter().map(|(f, b)| (format!("notes/{f}"), b)));
    let index = home_with(ours(), &[ours()], &[("notes", From::Own)]);
    assert_eq!(index.apps["notes"].from, From::Own);
    assert_eq!(told(&index), [From::Daedalus]);
    let index = home_with(ours(), &[("desk", desk)], &[("notes", From::Own)]);
    assert_eq!(index.apps["notes"].folder, "desk/notes");
    // Its folder is gone, or wrong: ours does not open the data it left.
    let index = home_with(ours(), &[], &[("notes", From::Own)]);
    assert!(index.apps.is_empty());
    assert_eq!(told(&index), [From::Daedalus]);
    let mut wrong = notes();
    wrong.remove("icon.svg");
    let index = home_with(ours(), &[("notes", wrong)], &[("notes", From::Own)]);
    assert!(index.apps.is_empty());
    assert_eq!(told(&index), [From::Own, From::Daedalus]);
    // Ours is gone from Daedalus: theirs does not open what it left.
    let index = home_with(
        ("memo", named("memo")),
        &[ours()],
        &[("notes", From::Daedalus)],
    );
    assert_eq!(index.apps.into_keys().collect::<Vec<_>>(), ["memo"]);
    // A part of theirs has the name of ours.
    let mut pens = named("pens");
    for (at, value) in [("/things/db", "/things/notes"), ("/runs/db", "/runs/notes")] {
        let app: Value = serde_json::from_slice(&pens["app.json"]).unwrap();
        pens = with(pens, "app.json", at, app.pointer(value).unwrap().clone());
    }
    let index = home_with(
        ("pens-db", named("pens-db")),
        &[("pens", pens)],
        &[("pens", From::Own)],
    );
    assert_eq!(index.apps.into_keys().collect::<Vec<_>>(), ["pens"]);
    assert_eq!(index.problems.len(), 1);
    assert!(index.problems[0]
        .says
        .contains("the name pens-db was yours first"));
}

/// One of ours says how much memory it may use; a person's own need not.
#[test]
fn ours_say_how_much_memory_they_use() {
    let endless = || app("/runs/notes/memoryMb", Value::Null);
    let ours = read(From::Daedalus, &[("notes", endless())]);
    assert!(ours.apps.is_empty());
    let why = "notes/app.json, runs.notes: \"memoryMb\" is missing";
    assert_eq!(said(ours), [why]);
    assert_eq!(own(endless()), [""; 0]);
}
