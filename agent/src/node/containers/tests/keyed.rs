//! An app open to whoever brings its key (`Who::Keyed`): what the front hears of
//! it, and what an agent makes of the record that does not know the word.

use super::*;
use crate::node::containers::{lead_to, load, save_at, shut};
use crate::node::front::tests::front;

const NAME: &str = "a.example.org";

fn opened(who: &str, name: &str) -> Value {
    let mut a = app("a", 'a');
    a["route"] = json!({"address": "web", "name": name, "door": "desk", "who": who});
    a
}

pub(crate) fn keyed() -> Plan {
    plan(&[("a", opened("keyed", NAME)), ("b", app("b", 'b'))])
}

#[test]
fn an_app_that_leaves_the_plan_takes_its_address_along() {
    let front = front(None, vec![]);
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    std::fs::create_dir_all(&dir).unwrap();
    front.open(dir.join("front.json"));
    let f = Fake::new();
    let tell = |f: &Fake| lead_to(&front, &f.runner(), None);
    for next in [
        plan(&[("b", app("b", 'b'))]),
        plan(&[("a", opened("devices", NAME))]),
        plan(&[("a", opened("keyed", "other.example.org"))]),
    ] {
        run(&f, &keyed()).unwrap();
        tell(&f);
        let key = front.open_address("a").unwrap();
        tell(&f);
        assert_eq!(front.key("a"), Some(key));
        // A plan that is only on its way may be taken back.
        let was = f.0.borrow().disk.clone();
        let mut disk = was.clone();
        disk.current = Some(next.clone());
        disk.next = Some(next.clone());
        f.0.borrow_mut().disk = disk;
        tell(&f);
        assert!(front.key("a").is_some());
        f.0.borrow_mut().disk = was;
        run(&f, &next).unwrap();
        tell(&f);
        assert_eq!(front.key("a"), None);
    }
    // Switched off, all have left.
    run(&f, &keyed()).unwrap();
    tell(&f);
    front.open_address("a").unwrap();
    f.runner().off().unwrap();
    tell(&f);
    assert_eq!(front.key("a"), None);
    std::fs::remove_dir_all(dir).unwrap();
}

/// The switch is off, and an app could not be stopped: nobody opens it, nor reads
/// that it starts. It is still in the plan, and so its address stays.
#[test]
fn what_could_not_be_switched_off_is_not_open() {
    let front = front(None, vec![]);
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    std::fs::create_dir_all(&dir).unwrap();
    front.open(dir.join("front.json"));
    let f = Fake::new();
    run(&f, &keyed()).unwrap();
    let mut r = f.runner();
    lead_to(&front, &r, None);
    let key = front.open_address("a").unwrap();
    assert_eq!(front.offers().len(), 1);
    let why = shut(&front, &mut r, |_| Err("a does not stop".into()));
    assert_eq!(why.unwrap_err(), "a does not stop");
    assert_eq!((front.offers(), front.key("a")), (vec![], Some(key)));
    shut(&front, &mut r, |r| r.off()).unwrap();
    assert_eq!((front.offers(), front.key("a")), (vec![], None));
    std::fs::remove_dir_all(dir).unwrap();
}

/// A copy remembers its app as it was. The agent before this one reads both files,
/// and neither has the word in a plan or an app.
#[test]
fn a_copy_of_an_app_open_to_a_key_is_read_too() {
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    let copy = |id: &str, stage| Copied {
        app: "a".into(),
        id: id.into(),
        stage,
        was: keyed().apps.remove("a"),
        folders: vec![],
        new: vec![],
        bytes: 1,
        at: String::new(),
    };
    let mut state = State {
        current: Some(keyed()),
        copies: vec![copy("x", Stage::Trial), copy("y", Stage::Kept)],
        ..Default::default()
    };
    save_at(&dir, &state).unwrap();
    assert_eq!(load(&dir).unwrap(), state);
    for file in ["state.json", "copies.json"] {
        let mut all = serde_json::from_slice(&std::fs::read(dir.join(file)).unwrap()).unwrap();
        assert!(daedalus_plan::kept::aside(&mut all).is_empty(), "{file}");
    }
    // The first file was written by the older agent.
    std::fs::write(dir.join("state.json"), "{}").unwrap();
    state = load(&dir).unwrap();
    let was = state.copies[0].was.as_ref().unwrap();
    assert_eq!(was.route.as_ref().unwrap().who, Who::Devices);
    std::fs::remove_dir_all(dir).unwrap();
}

/// What is kept with a plan or an app in it is written with `kept`, for the agent
/// before this one. A type that is new here is kept somewhere: write it so.
#[test]
fn every_type_that_is_kept_with_a_plan_is_known() {
    fn files(dir: &Path, all: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            match e.file_type().unwrap().is_dir() {
                true if e.file_name() == "tests" => {}
                true => files(&e.path(), all),
                false => all.push(e.path()),
            }
        }
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (mut all, mut found) = (vec![], BTreeSet::new());
    files(&src, &mut all);
    for file in all {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        if !text.contains("daedalus_plan::document") {
            continue;
        }
        let (mut read, mut of) = (false, String::new());
        for line in text.lines() {
            if line.starts_with("#[derive(") {
                read = line.contains("Deserialize");
            } else if line.starts_with("pub struct ") || line.starts_with("struct ") {
                of = line
                    .trim_end_matches(" {")
                    .rsplit(' ')
                    .next()
                    .unwrap()
                    .into();
            } else if line.starts_with('}') {
                (read, of) = (false, String::new());
            }
            let field = line.split_once(": ").filter(|_| read && !of.is_empty());
            let words = field.map(|(_, t)| t.split(|c: char| !c.is_alphanumeric()));
            if words.is_some_and(|mut w| w.any(|w| ["Plan", "App", "Carry"].contains(&w))) {
                found.insert(of.clone());
            }
        }
    }
    let found: Vec<_> = found.iter().map(String::as_str).collect();
    // Of state.rs, orders.rs and controller/placed.rs; `Carry` is in `Doing`.
    let known = ["Carry", "Copied", "Doing", "Kept", "State", "Waiting"];
    assert_eq!(found, known);
}

/// The words of agent 0.51.0 for the record, as it was released: what it does
/// not know in them it refuses, but in `last`.
pub(crate) mod released {
    use super::*;

    #[derive(Default, Deserialize, Serialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct State {
        pub current: Option<Value>,
        pub previous: Option<Value>,
        pub next: Option<Value>,
        folders: Value,
        ports: Value,
        images: Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        moved: Option<Value>,
        #[serde(skip_serializing_if = "Option::is_none")]
        removing: Option<Value>,
        pub last: Option<Last>,
    }

    #[derive(Deserialize, Serialize)]
    pub struct Last {
        pub id: u32,
        pub ok: bool,
        pub said: String,
        #[serde(default)]
        app: Option<String>,
    }

    /// Of what the home asked (orders.rs), whose own fields it passes over too.
    #[derive(Deserialize, Serialize)]
    pub struct Kept {
        pub number: u64,
        pub doing: Option<Doing>,
        pub answer: Option<Value>,
        pub apps: Vec<String>,
        pub runs: Option<Value>,
        pub left: Value,
    }

    #[derive(Deserialize, Serialize)]
    pub struct Doing {
        pub carry: Carry,
        tries: u32,
        brought: Vec<(String, String)>,
    }

    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct Carry {
        pub put: Value,
        going: Vec<String>,
        delete: Vec<String>,
        #[serde(default)]
        fresh: Vec<String>,
    }

    /// Who opens `a` there, as that agent reads the plan.
    pub fn who_opens_a(plan: &Value) -> Who {
        let mut plan: Plan = serde_json::from_value(plan.clone()).unwrap();
        plan.apps.remove("a").unwrap().route.unwrap().who
    }

    /// Of a plan only what is asked here: the route of an app that has one.
    #[derive(Deserialize)]
    pub struct Plan {
        pub apps: BTreeMap<String, App>,
    }

    #[derive(Deserialize)]
    pub struct App {
        #[serde(default)]
        pub route: Option<Route>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct Route {
        address: String,
        name: String,
        door: Option<String>,
        #[serde(default)]
        pub who: Who,
        #[serde(default)]
        home_network: bool,
        #[serde(default)]
        may_be_public: bool,
    }

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(rename_all = "camelCase")]
    pub enum Who {
        #[default]
        Devices,
        Invited,
        Everyone,
    }
}

#[test]
fn agent_0_51_0_reads_the_record_and_opens_the_app_at_home_alone() {
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    let file = dir.join("state.json");
    let f = Fake::new();
    run(&f, &keyed()).unwrap();
    run(&f, &plan(&[("a", opened("keyed", NAME))])).unwrap();
    let mut state = f.0.borrow().disk.clone();
    // Cut on its way, so the word is in all three; asked nothing yet, and once.
    state.next = Some(keyed());
    let asked = ContainersLast {
        id: 7,
        ok: true,
        said: "It runs.".into(),
        app: None,
        waits: false,
    };
    for last in [None, Some(asked)] {
        state.last = last;
        save_at(&dir, &state).unwrap();
        let text = std::fs::read(&file).unwrap();
        let mut old: released::State = serde_json::from_slice(&text).unwrap();
        assert_eq!(
            old.last.as_ref().unwrap().id,
            state.last.as_ref().map_or(0, |l| l.id)
        );
        for plan in [&old.current, &old.previous, &old.next] {
            let who = released::who_opens_a(plan.as_ref().unwrap());
            assert_eq!(who, released::Who::Devices);
        }
        // The word is back for the agent that knows it, in all three.
        assert_eq!(load(&dir).unwrap(), state);
        // The older one did something: its word counts, and nothing is public.
        let last = old.last.as_mut().unwrap();
        (last.id, last.said) = (last.id + 1, "It runs.".into());
        std::fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();
        let now = load(&dir).unwrap();
        for plan in [now.current, now.previous, now.next] {
            let route = plan.unwrap().apps["a"].route.clone().unwrap();
            assert_eq!(route.who, Who::Devices);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
