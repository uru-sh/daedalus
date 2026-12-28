use super::*;

fn site() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("first-apps-{}", crate::util::mint_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_pick_is_kept_once_beside_what_was_there() {
    let dir = site();
    let at = dir.as_path();
    assert!(picked(at).unwrap().is_empty());
    pick(at, "myspeed").unwrap();
    let first = std::fs::read(at.join("modules.json")).unwrap();
    pick(at, "myspeed").unwrap();
    assert_eq!(std::fs::read(at.join("modules.json")).unwrap(), first);
    pick(at, "metube").unwrap();
    let ids: Vec<_> = picked(at).unwrap().into_iter().collect();
    assert_eq!(ids, ["metube", "myspeed"]);
    // Nothing that is not offered, and no path.
    for no in ["grocy", "../x", ""] {
        assert!(pick(at, no).is_err(), "{no}");
    }
    // A record cut short is not taken for "nothing was picked".
    std::fs::write(at.join("modules.json"), "{\"modules\": {").unwrap();
    assert!(picked(at).is_err() && pick(at, "metube").is_err());
    std::fs::remove_dir_all(at).unwrap();
}

fn nothing() -> ContainersReport {
    ContainersReport::default()
}

fn pinned(
    ids: &BTreeSet<String>,
    list: &List,
    here: &ContainersReport,
) -> BTreeMap<String, String> {
    let chosen = starters().iter().filter(|(s, _)| ids.contains(&s.id));
    images(chosen, list, here)
}

/// It goes on running, and the others come.
#[test]
fn an_app_the_list_lost_stops_no_other() {
    let ids: Vec<&String> = starters().iter().map(|(s, _)| &s.id).collect();
    let (lost, other) = (ids[1], ids[2]);
    let mut list = List::clone(&tested::list());
    list.things.remove(lost);
    let all: BTreeSet<String> = [lost.clone(), other.clone()].into();
    let is = |images: BTreeMap<String, String>| {
        let plan = plan("Etc/UTC".into(), images).unwrap();
        plan.apps.into_keys().collect::<BTreeSet<_>>()
    };
    let images = pinned(&all, &list, &nothing());
    let why = lacks(&all, &images).unwrap();
    let name = starters()[1].1["name"].as_str().unwrap();
    assert!(
        why.starts_with(&format!("{name} does not run on this computer")),
        "{why}"
    );
    assert_eq!(is(images), [other.clone()].into());

    let runs = format!("ghcr.io/a-maker/app:1:{}", "a".repeat(64));
    let app = serde_json::from_value(json!({
        "id": lost, "name": name, "waiting": null, "addresses": [],
        "runs": [{ "name": lost, "image": runs, "running": true }],
    }));
    let here = ContainersReport {
        apps: vec![app.unwrap()],
        ..nothing()
    };
    let images = pinned(&all, &list, &here);
    assert_eq!(images[lost], runs);
    assert_eq!(lacks(&all, &images), None);
    assert_eq!(is(images), all);
}

fn manifest(id: &str) -> String {
    let of = |m: &&&str| m.contains(&format!("\"id\": \"{id}\""));
    MANIFESTS.iter().find(of).unwrap().to_string()
}

/// A server has Open WebUI for it, and its page is as it was.
#[test]
fn a_server_does_not_offer_the_chat() {
    assert_eq!(ids(), ["stirling-pdf", "metube", "myspeed"]);
}

#[test]
fn each_app_and_all_of_them_have_a_plan() {
    let ids: Vec<_> = starters().iter().map(|(s, _)| s.id.clone()).collect();
    assert_eq!(ids.len(), 4);
    let mut sets: Vec<BTreeSet<String>> = ids.iter().map(|i| [i.clone()].into()).collect();
    sets.push(ids.iter().cloned().collect());
    for set in sets {
        let plan = plan("Etc/UTC".into(), pinned(&set, &tested::list(), &nothing())).unwrap();
        assert_eq!(plan.apps.keys().cloned().collect::<BTreeSet<_>>(), set);
        for (id, app) in &plan.apps {
            // It works alone: nothing it asks of a server, no secret but one
            // that is made there, no name.
            assert!(app.sign_in.is_none() && app.clients.is_empty(), "{id}");
            assert_eq!(app.models.is_some(), id == "chat");
            assert!(daedalus_plan::manifest::parse(id, &manifest(id)).is_ok());
            assert_eq!(app.route.as_ref().unwrap().name, format!("{id}.localhost"));
            for run in app.runs.values() {
                assert!(run.image.contains("@sha256:"), "{id}: {}", run.image);
                assert!(run.limits.as_ref().unwrap().memory_mb.is_some(), "{id}");
            }
        }
    }
}

#[test]
fn a_size_is_known_for_both_processors() {
    let list = tested::list();
    for (s, _) in starters() {
        for processor in ["amd64", "arm64"] {
            let (_, build) = s.image(&list, processor).expect("a tested version");
            assert!(build.size > 1_000_000, "{}", s.id);
        }
        assert!(!s.does.contains('—') && s.does.ends_with('.'), "{}", s.id);
    }
}

#[test]
fn what_fails_is_tried_later_each_time_and_never_given_up() {
    let mut tries = Tries::due();
    assert!(tries.is_due());
    let waits: Vec<_> = (0..6)
        .map(|_| {
            tries.made();
            assert!(!tries.is_due());
            (tries.next - Instant::now()).as_secs_f64().round() as u64 / 60
        })
        .collect();
    assert_eq!(waits, [1, 2, 4, 8, 15, 15]);
}

#[test]
fn a_server_says_the_same_of_its_apps() {
    let set = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
    let home = on_server(Server {
        wanted: set(&["metube", "myspeed"]),
        runs: set(&["metube"]),
        doing: None,
        problem: Some("It did not work".into()),
    });
    assert!(home.server && home.stops.is_none());
    let said: Vec<_> = home
        .apps
        .iter()
        .map(|a| (a.id.as_str(), a.stands, a.address.as_deref()))
        .collect();
    assert_eq!(
        said,
        [
            ("stirling-pdf", Stands::Offered, None),
            ("metube", Stands::Runs, Some("http://metube.localhost")),
            ("myspeed", Stands::Coming, None),
        ]
    );
    assert_eq!(home.apps[2].problem.as_deref(), Some("It did not work"));
    assert_eq!(home.apps[1].problem, None);
}

/// Its service cannot ask podman, and its owner could install none there.
#[test]
fn a_server_is_not_asked_for_what_nixos_brings() {
    let mut here = Here::plenty();
    here.kind = crate::node::checks::Kind::Linux;
    here.rootless = None;
    let (s, _) = &starters()[0];
    let (_, image) = s.image(&tested::list(), "amd64").unwrap();
    assert!(unfit(s, "It", &here, (None, 0), true)
        .unwrap()
        .contains("no build"));
    assert!(unfit(s, "It", &here, (Some(&image), 0), false).is_some());
    assert_eq!(unfit(s, "It", &here, (Some(&image), 0), true), None);
    here.disk = Some(1);
    assert!(unfit(s, "It", &here, (Some(&image), 0), true).is_some());
}

#[test]
fn each_app_can_go_to_another_computer() {
    let all = placing().unwrap();
    for id in ids() {
        assert_eq!(all.cannot(id), Vec::<String>::new(), "{id}");
        assert!(all.apps[id].asks().is_empty(), "{id}");
        let plan = all.plan(id, "studio", None, &[]).unwrap();
        // The same version and the same ceiling as on the computer at home.
        for run in plan.apps[id].runs.values() {
            assert!(run.image.contains("@sha256:"), "{id}: {}", run.image);
            assert!(run.limits.as_ref().unwrap().memory_mb.is_some(), "{id}");
        }
    }
}
