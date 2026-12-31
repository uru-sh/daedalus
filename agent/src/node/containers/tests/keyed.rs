//! An app open to whoever brings its key (`Who::Keyed`): what the front hears of
//! it, and what an agent makes of the record that does not know the word.

use super::*;
use crate::node::containers::{lead_to, load, save_at};
use crate::node::front::tests::front;

const NAME: &str = "a.example.org";

fn opened(who: &str, name: &str) -> Value {
    let mut a = app("a", 'a');
    a["route"] = json!({"address": "web", "name": name, "door": "desk", "who": who});
    a
}

fn keyed() -> Plan {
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

/// The words of agent 0.51.0 for the record, as it was released: what it does
/// not know in them it refuses, but in `last`.
mod released {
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
        pub name: String,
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
            let plan = plan.clone().unwrap();
            let plan: released::Plan = serde_json::from_value(plan).unwrap();
            let route = plan.apps["a"].route.as_ref().unwrap();
            assert_eq!(
                (route.name.as_str(), &route.who),
                (NAME, &released::Who::Devices)
            );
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
