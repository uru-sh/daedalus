use super::*;

fn site() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("first-apps-{}", crate::util::mint_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Two of the ones a home offers, whichever they are, in the order of a set.
fn two() -> [&'static str; 2] {
    let mut two = [ids()[0], ids()[1]];
    two.sort();
    two
}

#[test]
fn a_pick_is_kept_once_beside_what_was_there() {
    let [one, other] = two();
    let dir = site();
    let at = dir.as_path();
    assert!(picked(at).unwrap().is_empty());
    pick(at, other).unwrap();
    let first = std::fs::read(at.join("modules.json")).unwrap();
    pick(at, other).unwrap();
    assert_eq!(std::fs::read(at.join("modules.json")).unwrap(), first);
    pick(at, one).unwrap();
    let ids: Vec<_> = picked(at).unwrap().into_iter().collect();
    assert_eq!(ids, [one, other]);
    // Nothing that is not offered, and no path.
    for no in ["grocy", "../x", ""] {
        assert!(pick(at, no).is_err(), "{no}");
    }
    // A record cut short is not taken for "nothing was picked".
    std::fs::write(at.join("modules.json"), "{\"modules\": {").unwrap();
    assert!(picked(at).is_err() && pick(at, one).is_err());
    std::fs::remove_dir_all(at).unwrap();
}

/// A server has Open WebUI for it, and its page is as it was.
#[test]
fn a_server_does_not_offer_the_chat() {
    assert!(!ids().contains(&"chat") && known("chat").is_some());
}

#[test]
fn each_app_and_all_of_them_have_a_plan() {
    let ids: Vec<_> = starters().iter().map(|s| s.id.clone()).collect();
    let mut sets: Vec<BTreeSet<String>> = ids.iter().map(|i| [i.clone()].into()).collect();
    sets.push(ids.iter().cloned().collect());
    for set in sets {
        let plan = plan("Etc/UTC".into(), &set).unwrap();
        assert_eq!(plan.apps.keys().cloned().collect::<BTreeSet<_>>(), set);
        for (id, app) in &plan.apps {
            // It works alone: nothing it asks of a server, no secret but one
            // that is made there, no name.
            assert!(app.sign_in.is_none() && app.clients.is_empty(), "{id}");
            assert_eq!(app.models.is_some(), id == "chat");
            let manifest = known(id).unwrap().manifest.clone();
            assert!(daedalus_plan::manifest::read(id, manifest).is_ok());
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
    for s in starters() {
        for processor in ["amd64", "arm64"] {
            assert!(
                s.download.get(processor).is_some_and(|mb| *mb > 0),
                "{}",
                s.id
            );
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
    let [one, other] = two();
    let home = on_server(Server {
        wanted: set(&[one, other]),
        runs: set(&[one]),
        doing: None,
        problem: Some("It did not work".into()),
    });
    assert!(home.server && home.stops.is_none());
    let of = |id: &str| home.apps.iter().find(|a| a.id == id).unwrap();
    let (runs, coming) = (of(one), of(other));
    assert_eq!(runs.stands, Stands::Runs);
    let address = format!("http://{one}.localhost");
    assert_eq!(runs.address.as_ref(), Some(&address));
    assert_eq!(runs.problem, None);
    assert_eq!((coming.stands, &coming.address), (Stands::Coming, &None));
    assert_eq!(coming.problem.as_deref(), Some("It did not work"));
}

/// A wrong folder holds nobody up: its app stays as it runs, and the runner is
/// asked for the others alone.
#[test]
fn an_app_with_a_wrong_folder_stays_as_it_is() {
    let set = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
    let known = |id: &str| ["notes", "clock", "torn-need", "old"].contains(&id);
    let wrong = |id: &str| id.starts_with("torn");
    let of = |on: &[&str], here: &[&str]| Change::of(&set(on), &set(here), &known, &wrong);
    // One runs and its folder broke, one asks for what nobody does here any
    // more, one never ran: none is named, so none is touched.
    let on = ["notes", "clock", "torn", "torn-need", "torn-new"];
    let change = of(&on, &["notes", "torn", "torn-need"]);
    assert_eq!(change.put, set(&["clock", "notes"]));
    assert_eq!((change.going, change.gone), (set(&[]), false));
    // One without a folder stops, one put here by hand does not.
    let change = of(&["notes", "lost"], &["notes", "lost", "by-hand", "old"]);
    assert_eq!(change.put, set(&["notes"]));
    assert_eq!((change.going, change.gone), (set(&["lost", "old"]), true));
}

/// Its service cannot ask podman, and its owner could install none there.
#[test]
fn a_server_is_not_asked_for_what_nixos_brings() {
    let mut here = Here::plenty();
    here.kind = crate::node::checks::Kind::Linux;
    here.rootless = None;
    let s = &starters()[0];
    assert!(unfit(s, &here, (700, 0), false).is_some());
    assert_eq!(unfit(s, &here, (700, 0), true), None);
    here.disk = Some(1);
    assert!(unfit(s, &here, (700, 0), true).is_some());
}

#[test]
fn each_app_can_go_to_another_computer() {
    let all = placing().unwrap();
    for id in ids() {
        assert_eq!(all.cannot(id), Vec::<String>::new(), "{id}");
        assert!(all.apps[id].asks().is_empty(), "{id}");
        let plan = all.plan(id, "studio", &[]).unwrap();
        // The same version and the same ceiling as on the computer at home.
        for run in plan.apps[id].runs.values() {
            assert!(run.image.contains("@sha256:"), "{id}: {}", run.image);
            assert!(run.limits.as_ref().unwrap().memory_mb.is_some(), "{id}");
        }
    }
}

/// A folder that nothing here knows by name is one more app of the page: its
/// words, its picture and its versions are its own.
#[test]
fn an_unknown_folder_is_one_more_app() {
    let of = |at: &str| {
        let at = format!("{}/../nix/tests/{at}", env!("CARGO_MANIFEST_DIR"));
        Folders::read(std::iter::once(at.into()))
    };
    let all = starters_of(&of("folders"));
    let notes = all.iter().find(|s| s.id == "notes").unwrap();
    assert_eq!(notes.cannot, None);
    assert_eq!(
        (notes.name.as_str(), notes.memory_mb, notes.on_server),
        ("Notes", 128, false)
    );
    assert!(notes.does.starts_with("Keeps what you write"));
    let plan = plan_of("Etc/UTC".into(), &[notes]).unwrap();
    let run = &plan.apps["notes"].runs["notes"];
    assert!(run
        .image
        .starts_with("docker.io/example/notes:1.4.0@sha256:"));

    // Ours stand as they stood, whatever is wrong beside them.
    let beside = of("folders-wrong");
    assert!(!beside.index.problems.is_empty());
    let ours = |all: &[Starter]| {
        let ours = all.iter().filter(|s| s.id != "notes");
        ours.map(|s| s.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(ours(&starters_of(&beside)), ours(&all));
}
