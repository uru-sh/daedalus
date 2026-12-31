use super::super::*;
use crate::list::before::{files, files_back};
use crate::node::containers::tests::keyed::{keyed, released};
use daedalus_plan::document::Who;
use serde_json::{json, Value};

/// A choice that waits, of an app open to a key: the home before this one reads it,
/// with the app open to its person's devices.
#[test]
fn a_home_of_0_51_0_reads_a_choice_open_to_a_key() {
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    std::fs::create_dir_all(&dir).unwrap();
    let row = json!({
        "name": "A", "on": {"id": "desk", "key": Bytes32([7; 32]), "name": "Desk"},
        "wanted": true, "plan": keyed(), "since": 1, "is": "coming",
    });
    let kept = Kept {
        apps: [("a".to_string(), serde_json::from_value(row).unwrap())].into(),
        ..Default::default()
    };
    let homes = Homes::new(&dir, crate::controller::homes::plainly);
    let places = Places::open(&dir, homes, |_| Ok(None));
    places.keep(&mut places.held(), kept).unwrap();
    let text = || serde_json::from_slice::<Value>(&std::fs::read(dir.join(FILE)).unwrap()).unwrap();
    assert!(kept::aside(&mut text()).is_empty());
    let who = || {
        let kept = read(&dir).unwrap();
        let plan = kept.apps["a"].plan.as_ref().unwrap();
        plan.apps["a"].route.as_ref().unwrap().who
    };
    assert_eq!(who(), Who::Keyed);

    files_back(&dir).unwrap();
    let put = &text()["a"]["order"]["put"];
    assert_eq!(released::who_opens_a(put), released::Who::Devices);
    files(&dir).unwrap();
    assert_eq!(who(), Who::Devices);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Its Daedalus went back to one that does not know keys. A list says every app
/// again, and this one stays as it is there, with no word of its plan.
#[test]
fn an_app_open_to_a_key_is_not_said_again_to_a_computer_that_went_back() {
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    std::fs::create_dir_all(&dir).unwrap();
    let on = json!({"id": "desk", "key": Bytes32([7; 32]), "name": "Desk"});
    let row = json!({
        "name": "A", "on": on, "wanted": true, "plan": keyed(),
        "since": 1, "done": 1, "sent": true, "is": "runs", "data": true,
    });
    let list = json!({"number": 2, "done": 1, "on": on});
    let kept = Kept {
        apps: [("a".to_string(), serde_json::from_value(row).unwrap())].into(),
        lists: [("desk".to_string(), serde_json::from_value(list).unwrap())].into(),
        ..Default::default()
    };
    let homes = Homes::new(&dir, crate::controller::homes::plainly);
    let places = Places::open(&dir, homes, |_| Ok(None));
    places.keep(&mut places.held(), kept).unwrap();
    let registry = Registry::new(Arc::default(), Default::default());
    for (version, says) in [("0.53.0", true), ("0.52.0", false), ("0.53.1", true)] {
        registry.says_version([7; 32], version);
        let next = places.due().remove(0);
        let lines = places.lines(&registry, &next).unwrap().unwrap();
        let text = serde_json::to_string(&lines).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(text.contains("keyed"), says, "{version}: {text}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
