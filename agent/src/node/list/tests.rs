use super::*;
use crate::list::before::{files, files_back};
use crate::node::containers::tests::keyed::{keyed, released};
use daedalus_plan::document::Who;

fn who(plan: &Option<Plan>) -> Who {
    plan.as_ref().unwrap().apps["a"].route.as_ref().unwrap().who
}

/// The words of agent 0.51.0 for what the home asked, as it was released. It passes
/// over a field of `Kept` that it does not know, and refuses one of `Carry`.
#[derive(Deserialize, Serialize)]
struct OldKept {
    number: u64,
    doing: Option<OldDoing>,
    answer: Option<Value>,
    apps: Vec<String>,
    runs: Option<Value>,
    left: Value,
}

#[derive(Deserialize, Serialize)]
struct OldDoing {
    carry: OldCarry,
    tries: u32,
    brought: Vec<(String, String)>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OldCarry {
    put: Value,
    going: Vec<String>,
    delete: Vec<String>,
    #[serde(default)]
    fresh: Vec<String>,
}

/// No plan in the file has the word `keyed`, so agent 0.51.0 reads what an update
/// that goes back left it, and has the app open to its person's devices. What it is
/// asked then counts.
#[test]
fn agent_0_51_0_reads_what_was_asked_and_its_word_counts() {
    let data = std::env::temp_dir().join(crate::util::mint_id());
    let dir = data.join("containers");
    let mut line = Entry::new("app/a/a", 3, Is::Coming);
    line.plan = Some(keyed());
    let kept = Kept {
        number: 3,
        lines: [("a".to_string(), line)].into(),
        runs: Some(keyed()),
        ..Default::default()
    };
    write(&dir, &kept).unwrap();
    let text = || serde_json::from_slice::<Value>(&std::fs::read(dir.join(FILE)).unwrap()).unwrap();
    assert!(kept::aside(&mut text()).is_empty());
    let now = read(&dir).unwrap();
    assert_eq!(who(&now.lines["a"].plan), Who::Keyed);
    assert_eq!(who(&now.runs), Who::Keyed);

    files_back(&data).unwrap();
    let mut old: OldKept = serde_json::from_value(text()).unwrap();
    for plan in [
        &old.doing.as_ref().unwrap().carry.put,
        old.runs.as_ref().unwrap(),
    ] {
        assert_eq!(released::who_opens_a(plan), released::Who::Devices);
    }
    // It writes the file with every order it takes.
    old.number += 1;
    std::fs::write(dir.join(FILE), serde_json::to_vec(&old).unwrap()).unwrap();
    files(&data).unwrap();
    let now = read(&dir).unwrap();
    assert_eq!(who(&now.lines["a"].plan), Who::Devices);
    assert_eq!(who(&now.runs), Who::Devices);
    std::fs::remove_dir_all(data).unwrap();
}
