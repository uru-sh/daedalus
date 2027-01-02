//! What the pages read of the record. The orders themselves are proven between
//! processes in controller/line/tests/orders.rs.
use super::*;
use crate::controller::link::Limits;
use crate::core::status::StatusDocument;
use crate::node::containers::AppsMemory;
use serde_json::json;

#[cfg(not(windows))]
mod keyed;

const KEY: [u8; 32] = [7; 32];

/// A Mac whose small Linux has 2 GB, with these apps and the MB each has.
fn mac(apps: &[(&str, u64)]) -> NodeSummary {
    let app = |(id, memory): &(&str, u64)| {
        json!({
            "id": id, "name": id, "memory": memory,
            "waiting": null, "runs": [], "addresses": [],
        })
    };
    let app = |a| serde_json::from_value(app(a)).unwrap();
    let now = apps.iter().map(|(_, mb)| mb).sum::<u64>();
    let containers = ContainersReport {
        memory: Some(AppsMemory {
            least: 2048,
            most: 4096,
            now: (now + 512).max(2048),
            apps: now,
        }),
        apps: apps.iter().map(app).collect(),
        ..Default::default()
    };
    NodeSummary {
        public_key: hex::encode(KEY),
        status: Some(StatusDocument {
            containers: Some(containers),
            ..Default::default()
        }),
        ..crate::api::wire::tests::summary()
    }
}

/// `app` ordered there, and it asks for `mb`.
fn put(places: &Places, registry: &Registry, app: &str, mb: u64) {
    let its = json!({
        "name": app, "icon": "x", "folders": {}, "addresses": {},
        "runs": {"web": {
            "image": "example.org/a:1", "environment": {}, "mounts": [],
            "limits": {"memoryMb": mb},
        }},
    });
    let on = Computer {
        id: "c7".into(),
        key: Bytes32(KEY),
        name: "mini".into(),
    };
    let put = Put {
        app: app.into(),
        on,
        plan: Plan {
            version: daedalus_plan::document::VERSION,
            machine: "mini".into(),
            homes: [(app.to_string(), 1)].into(),
            timezone: None,
            apps: [(app.to_string(), serde_json::from_value(its).unwrap())].into(),
        },
        values: BTreeMap::new(),
        only: None,
        answers: Answers::new(),
        disks: Default::default(),
        by: "ada".into(),
    };
    places.put(registry, put).unwrap();
}

/// The sentence before *Take it off*, *Delete it* and *Run it again*.
#[test]
fn a_row_says_when_the_other_apps_are_away_for_it() {
    let dir = std::env::temp_dir().join(format!("placed-{}", crate::util::mint_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let places = Places::open(&dir, Homes::new(&dir, homes::plainly), |_| Ok(None));
    let registry = Registry::new(Arc::default(), Limits::default());
    put(&places, &registry, "big", 2000);
    let away = |apps: &[(&str, u64)]| {
        let rows = places.on(&registry, &[mac(apps)]).unwrap();
        rows.iter().find(|r| r.app == "big").unwrap().others_wait
    };
    // It is there, and the Linux gets smaller once it left.
    assert!(away(&[("a", 500), ("big", 2000)]));
    assert!(!away(&[("a", 500), ("big", 1000)]), "it has the least");
    // It is off, and comes back with what it asked for.
    assert!(away(&[("a", 500)]));
    assert!(!away(&[]), "nobody is there");

    // Another is on its way there and counts already, but never for itself.
    let there = |app: &str| {
        let all = places.there(&mac(&[("a", 100)]), app).unwrap();
        all.memory.unwrap().apps
    };
    assert_eq!((there("new"), there("big")), (2100, 100));
    // An update on its way counts with what it asks for more.
    let update = places.there(&mac(&[("a", 100), ("big", 500)]), "new");
    assert_eq!(update.unwrap().memory.unwrap().apps, 2100);
    let mut other = mac(&[("a", 100)]);
    other.public_key = hex::encode([8; 32]);
    let there = places.there(&other, "new").unwrap();
    assert_eq!(there.memory.unwrap().apps, 100, "it goes to another one");

    // Its computer has it, and somebody takes it off: it is not on its way.
    places.change(|kept| {
        let row = kept.apps.get_mut("big").unwrap();
        (row.done, row.is) = (row.since, Is::Runs);
        true
    });
    places.take_off("big", false).unwrap();
    let there = places.there(&mac(&[("a", 100)]), "new").unwrap();
    assert_eq!(there.memory.unwrap().apps, 100, "it leaves");
    std::fs::remove_dir_all(&dir).unwrap();
}
