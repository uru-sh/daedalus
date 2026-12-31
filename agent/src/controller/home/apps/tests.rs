use super::whose::{older, theirs, WERE_OURS};
use super::*;
use crate::node::containers::tested::on;
use crate::node::containers::AppsMemory;

fn site() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("first-apps-{}", crate::util::mint_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Two of the ones every home offers and the list knows, whichever they are, in
/// the order of a set. None in a tree whose folders were taken out.
fn two() -> Option<[&'static str; 2]> {
    let mut ids = can().filter(|s| s.on_server && s.own.is_none());
    let mut next = || ids.next().map(|s| s.id.as_str());
    Some([next()?, next()?])
}

/// The ones that run here, as the page offers them.
fn can() -> impl Iterator<Item = &'static Starter> {
    starters().iter().filter(|s| s.cannot.is_none())
}

#[test]
fn a_pick_is_kept_once_beside_what_was_there() {
    let Some([one, other]) = two() else { return };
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
    // It says whose it is.
    assert_eq!(modules(at).unwrap()["modules"][one]["from"], "daedalus");
    // Nothing that is not offered, and no path.
    for no in ["nobody", "../x", ""] {
        assert!(pick(at, no).is_err(), "{no}");
    }
    // A record cut short is not taken for "nothing was picked".
    std::fs::write(at.join("modules.json"), "{\"modules\": {").unwrap();
    assert!(picked(at).is_err() && pick(at, one).is_err());
    std::fs::remove_dir_all(at).unwrap();
}

fn nothing() -> ContainersReport {
    ContainersReport::default()
}

fn of(ids: &BTreeSet<String>, list: &List, here: &ContainersReport) -> Chosen<'static> {
    chosen(
        starters().iter().filter(|s| ids.contains(&s.id)),
        list,
        here,
    )
}

/// The list is another after a fetch, with no restart between: the next app
/// gets the version it says then, and the page the size of that one.
#[test]
fn an_app_gets_what_the_list_says_then() {
    let Some([one, _]) = two() else { return };
    let of = |list: &List| {
        let plan = plan(
            "Etc/UTC".into(),
            &of(&[one.into()].into(), list, &nothing()),
        )
        .unwrap();
        let run = plan.apps[one].runs.values().next().unwrap().image.clone();
        let architecture = architecture(&this_computer());
        let images = known(one).unwrap().images(list, architecture).unwrap();
        let size: u64 = images.values().map(|(_, b)| b.size).sum();
        (run, size)
    };
    let mut list = List::clone(&tested::list());
    let before = of(&list);
    let now = &mut list.things.get_mut(one).unwrap().now;
    for build in now.builds.values_mut() {
        build.digest = format!("sha256:{}", "b".repeat(64));
        build.size += 1;
    }
    now.from = Some("ghcr.io/a-maker/app:99".into());
    let image = format!("ghcr.io/a-maker/app:99@sha256:{}", "b".repeat(64));
    assert_eq!(of(&list), (image, before.1 + 1));
}

/// It goes on running, and the others come.
#[test]
fn an_app_the_list_lost_stops_no_other() {
    let Some(two) = two() else { return };
    let [lost, other] = two.map(String::from);
    let (lost, other) = (&lost, &other);
    let mut list = List::clone(&tested::list());
    list.things.remove(lost);
    let all: BTreeSet<String> = [lost.clone(), other.clone()].into();
    let is = |chosen: &Chosen| {
        let plan = plan("Etc/UTC".into(), chosen).unwrap();
        plan.apps.into_keys().collect::<BTreeSet<_>>()
    };
    let images = of(&all, &list, &nothing());
    let why = lacks(&all, &images).unwrap();
    let name = &known(lost).unwrap().name;
    assert!(
        why.starts_with(&format!("{name} does not run on this computer")),
        "{why}"
    );
    assert_eq!(is(&images), [other.clone()].into());

    let runs = format!("ghcr.io/a-maker/app:1:{}", "a".repeat(64));
    let app = serde_json::from_value(json!({
        "id": lost, "name": name, "waiting": null, "addresses": [],
        "runs": [{ "name": lost, "image": runs, "running": true }],
    }));
    let here = ContainersReport {
        apps: vec![app.unwrap()],
        ..nothing()
    };
    let images = of(&all, &list, &here);
    let (_, its) = images.iter().find(|(s, _)| s.id == *lost).unwrap();
    assert!(its.values().all(|image| *image == runs));
    assert_eq!(lacks(&all, &images), None);
    assert_eq!(is(&images), all);
}

/// A server asks its models at LiteLLM and has Open WebUI for that.
#[test]
fn a_server_does_not_offer_what_asks_the_home_for_models() {
    let models = |need: &Value| need["offer"] == "models";
    let asks = |s: &&Starter| {
        s.manifest["needs"]
            .as_object()
            .unwrap()
            .values()
            .any(models)
    };
    let all: Vec<_> = can().filter(asks).map(|s| s.id.as_str()).collect();
    assert!(all.iter().all(|id| !server_ids().contains(id)), "{all:?}");
}

fn read(own: &str, written: &[(&str, From)]) -> Folders {
    let at = format!("{}/../nix/tests/{own}", env!("CARGO_MANIFEST_DIR"));
    let written = written.iter().map(|(id, from)| (id.to_string(), *from));
    Folders::read(std::iter::once(at.into()), &written.collect())
}

/// The plan of each app that a home of 0.51.0 had, with no image: what it runs,
/// where its data is and whose, what it is called and which secrets it has.
#[test]
fn the_apps_of_a_home_of_0_51_keep_their_data_and_their_names() {
    let had: BTreeMap<String, Value> =
        serde_json::from_str(include_str!("fixtures/before-0.51.json")).unwrap();
    assert_eq!(had.keys().collect::<Vec<_>>(), WERE_OURS);
    // One that has no folder any more has no plan.
    for (id, mut had) in had.into_iter().filter(|(id, _)| known(id).is_some()) {
        let set = [id.clone()].into();
        let plan = plan("Etc/UTC".into(), &of(&set, &tested::list(), &nothing())).unwrap();
        let mut now = serde_json::to_value(&plan.apps[&id]).unwrap();
        for (_, run) in now["runs"].as_object_mut().unwrap() {
            run["image"] = "".into();
        }
        for app in [&mut had, &mut now] {
            // Its picture, and that a server with a domain may show it to all.
            app["icon"].take();
            app["route"]["mayBePublic"].take();
            for (_, run) in app["runs"].as_object_mut().unwrap() {
                let mounts = run["mounts"].as_array_mut().unwrap();
                mounts.sort_by_key(|m| m["target"].to_string());
            }
        }
        if id == "chat" {
            // The same secret under the same variable: the plan names both now.
            let variable = had["secrets"]["session"]["variable"].take();
            let run = &mut had["runs"]["chat"];
            run.as_object_mut().unwrap().remove("secrets");
            run["environment"][variable.as_str().unwrap()] = json!([{"secret": "session"}]);
            had["secrets"]["session"]["variable"] = "VALUE".into();
            // What it says who it is with is `app` since 0.52, and made anew:
            // only the home and this app read it.
            had["models"] = "app".into();
            had["runs"]["chat"]["environment"]["OPENAI_API_KEY"] = json!([{"secret": "app"}]);
            had["secrets"]["app"] = had["secrets"]["models"].take();
            had["secrets"].as_object_mut().unwrap().remove("models");
        }
        assert_eq!(now, had, "{id}");
    }
}

/// The one step, on the record as 0.51.0 left it: ours stay ours, theirs stays
/// theirs also when Daedalus brings one with its name, and nothing goes off.
#[test]
fn a_home_of_0_51_writes_down_whose_its_apps_are_once() {
    let [chat, metube, ..] = WERE_OURS;
    // One of its own, whose name one of ours has since.
    let ours = &folders().index.apps;
    let late = ours.keys().find(|id| !WERE_OURS.contains(&id.as_str()));
    let late = late.unwrap().as_str();
    let mut site = json!({"managedBy": "x", "version": 1, "modules": {
        metube: {"enabled": true}, chat: {"enabled": true},
        late: {"enabled": true, "kept": 1}, "notes": {"enabled": false},
    }});
    let step = |site: &mut Value| {
        let new = older(site);
        let many = new.len();
        for (id, m) in new {
            site["modules"][id] = m;
        }
        many
    };
    assert_eq!(step(&mut site), 4);
    assert_eq!(
        site["modules"],
        json!({
            metube: {"enabled": true, "from": "daedalus"},
            chat: {"enabled": true, "from": "daedalus"},
            late: {"enabled": true, "kept": 1, "from": "own"},
            "notes": {"enabled": false, "from": "own"},
        })
    );
    assert_eq!((step(&mut site), &site["version"]), (0, &json!(1)));

    // Its own has no folder now: ours does not start on its data.
    let own = |from| {
        let all = read("nowhere", &[(late, from)]);
        all.index.apps.contains_key(late)
    };
    assert!(own(From::Daedalus) && !own(From::Own));
}

/// A folder is written down as soon as it is read, before anybody picks it.
#[test]
fn a_folder_of_the_home_is_written_down_when_it_is_first_seen() {
    let all = read("folders", &[]);
    let new = theirs(&json!({"modules": {}}), &all);
    let of = |id: &str| new.iter().find(|(i, _)| i == id).map(|(_, m)| m.clone());
    assert_eq!(of("notes"), Some(json!({"enabled": false, "from": "own"})));
    assert!(ids().iter().all(|ours| of(ours).is_none()));
    let on = json!({"modules": {"notes": {"enabled": true, "from": "own"}}});
    assert!(theirs(&on, &all).iter().all(|(id, _)| id != "notes"));
}

#[test]
fn each_app_and_all_of_them_have_a_plan() {
    let ids: Vec<_> = can().map(|s| s.id.clone()).collect();
    let mut sets: Vec<BTreeSet<String>> = ids.iter().map(|i| [i.clone()].into()).collect();
    sets.push(ids.iter().cloned().collect());
    for set in sets {
        let plan = plan("Etc/UTC".into(), &of(&set, &tested::list(), &nothing())).unwrap();
        assert_eq!(plan.apps.keys().cloned().collect::<BTreeSet<_>>(), set);
        for (id, app) in &plan.apps {
            // It works alone: nothing it asks of a server, no secret but one
            // that is made there, no name.
            assert!(app.sign_in.is_none() && app.clients.is_empty(), "{id}");
            assert_eq!(app.models.is_none(), server_ids().contains(&id.as_str()));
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
    let list = tested::list();
    for s in can() {
        for processor in ["amd64", "arm64"] {
            let images = s.images(&list, processor).expect("a tested version");
            let small = images.values().any(|(_, b)| b.size < 1_000_000);
            assert!(!images.is_empty() && !small, "{}", s.id);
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
    let Some([one, other]) = two() else { return };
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

/// Before the yes: a Mac that needs more memory for one more starts the others again.
#[test]
fn an_app_says_that_the_others_are_away_for_it() {
    let Some([one, other]) = two() else { return };
    let app = serde_json::from_value(json!({
        "id": one, "name": one, "waiting": null, "addresses": [], "runs": [],
    }));
    let mut here = ContainersReport {
        apps: vec![app.unwrap()],
        ..nothing()
    };
    let said = |here: &ContainersReport| {
        let home = page(Stand {
            wanted: [one.to_string()].into(),
            runs: [one.to_string()].into(),
            doing: None,
            problem: None,
            report: here,
            stops: None,
            server: false,
            address: &|_| None,
        });
        let of = |id: &str| home.apps.iter().find(|a| a.id == id).unwrap().others_wait;
        (of(one), of(other))
    };
    assert_eq!(said(&here), (false, false), "no Mac");
    here.memory = Some(AppsMemory {
        apps: 2048,
        ..AppsMemory::of(8 << 30)
    });
    assert_eq!(said(&here), (false, true));
    here.apps.clear();
    assert_eq!(said(&here), (false, false), "nobody is there");
}

/// Two picked one after the other: the first is not there yet, and counts.
#[test]
fn an_app_that_is_still_coming_counts_already() {
    let Some([one, other]) = two() else { return };
    let app = |id: &str| {
        let app = json!({
            "id": id, "name": id, "waiting": null, "addresses": [], "runs": [],
        });
        serde_json::from_value(app).unwrap()
    };
    let mut here = ContainersReport {
        apps: vec![app("here")],
        ..nothing()
    };
    let mut memory = AppsMemory::of(8 << 30);
    memory.apps = memory.least - 512 - known(other).unwrap().memory_mb;
    here.memory = Some(memory);
    let away = |here: &ContainersReport, wanted: &[&str]| {
        let home = page(Stand {
            wanted: wanted.iter().map(|id| id.to_string()).collect(),
            runs: BTreeSet::new(),
            doing: None,
            problem: None,
            report: here,
            stops: None,
            server: false,
            address: &|_| None,
        });
        let of = home.apps.iter().find(|a| a.id == other);
        of.unwrap().others_wait
    };
    assert!(!away(&here, &[]) && away(&here, &[one]));
    // Once it is there it keeps what it has, whatever the catalog says by now.
    here.apps.push(app(one));
    assert!(!away(&here, &[one]));
}

/// One more app comes, and nobody was told that those here would be away.
#[test]
fn an_app_that_is_here_keeps_its_version_and_its_memory() {
    let Some([one, _]) = two() else { return };
    let its = chosen(can().filter(|s| s.id == one), &tested::list(), &nothing());
    let new = plan("Etc/UTC".into(), &its).unwrap();
    let (name, run) = new.apps[one].runs.first_key_value().unwrap();
    assert!(run.limits.as_ref().unwrap().memory_mb.unwrap() > 1);
    for had in [Some(1), None] {
        let app = serde_json::from_value(json!({
            "id": one, "name": one, "waiting": null, "addresses": [],
            "runs": [{"name": name, "image": "old", "running": true, "memory": had}],
        }));
        let here = ContainersReport {
            apps: vec![app.unwrap()],
            ..nothing()
        };
        let mut put = new.clone();
        stay(&mut put, &here);
        let run = &put.apps[one].runs[name];
        let memory = run.limits.as_ref().and_then(|l| l.memory_mb);
        assert_eq!((run.image.as_str(), memory), ("old", had));
    }
}

/// A wrong folder holds nobody up: its app stays as it runs, and the runner is
/// asked for the others alone.
#[test]
fn an_app_with_a_wrong_folder_stays_as_it_is() {
    let set = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
    let known = |id: &str| ["notes", "clock", "torn-need", "old"].contains(&id);
    let wrong = |id: &str| id.starts_with("torn");
    let of = |on: &[&str], here: &[&str], left: &[&str]| {
        Change::of(&set(on), (&set(here), &set(left)), &known, &wrong)
    };
    // One runs and its folder broke, one asks for what nobody does here any
    // more, one never ran: none is named, so none is touched.
    let on = ["notes", "clock", "torn", "torn-need", "torn-new"];
    let change = of(&on, &["notes", "torn", "torn-need"], &["torn-new"]);
    assert_eq!(change.put, set(&["clock", "notes"]));
    assert_eq!((change.going, change.gone), (set(&[]), set(&[])));
    // One without a folder stops, one put here by hand does not.
    let here = ["notes", "lost", "by-hand", "old"];
    let change = of(&["notes", "lost"], &here, &["clock", "off-and-lost"]);
    assert_eq!(change.put, set(&["notes"]));
    assert_eq!(
        (change.going, change.gone),
        (set(&["lost", "old"]), set(&["lost", "off-and-lost"]))
    );
}

/// Its service cannot ask podman, and its owner could install none there.
#[test]
fn a_server_is_not_asked_for_what_nixos_brings() {
    let mut here = Here::plenty();
    here.kind = crate::node::checks::Kind::Linux;
    here.rootless = None;
    let Some([one, _]) = two() else { return };
    let s = known(one).unwrap();
    let images = s.images(&tested::list(), "amd64");
    let none = unfit(s, &here, (None, 0), true).unwrap();
    assert!(none.contains("no build"), "{none}");
    assert!(unfit(s, &here, (images.as_ref(), 0), false).is_some());
    assert_eq!(unfit(s, &here, (images.as_ref(), 0), true), None);
    here.disk = Some(1);
    assert!(unfit(s, &here, (images.as_ref(), 0), true).is_some());
}

#[test]
fn each_app_can_go_to_another_computer() {
    let all = placing().unwrap();
    for id in can().map(|s| s.id.as_str()) {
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

/// A folder that nothing here knows by name is one more app of the page: its
/// words, its picture and its versions are its own.
#[test]
fn an_unknown_folder_is_one_more_app() {
    let of = |at: &str| read(at, &[]);
    let all = starters_of(&of("folders"));
    let notes = all.iter().find(|s| s.id == "notes").unwrap();
    assert_eq!(notes.cannot, None);
    assert_eq!(
        (notes.name.as_str(), notes.memory_mb, notes.on_server),
        ("Notes", 128, false)
    );
    assert!(notes.does.starts_with("Keeps what you write"));
    let its = chosen(std::iter::once(notes), &tested::list(), &nothing());
    let plan = plan("Etc/UTC".into(), &its).unwrap();
    let image = &plan.apps["notes"].runs["notes"].image;
    assert!(image.starts_with("docker.io/example/notes:1.4.0@sha256:"));
    // On a computer of the other kind it is that one's own build.
    let versions = &of("folders").versions;
    for (processor, digit) in [("amd64", "1"), ("arm64", "2")] {
        let there = on(&[&tested::list(), versions], image, processor).unwrap();
        assert!(there.ends_with(&digit.repeat(64)), "{there}");
    }

    // A program nobody tried stops the app, unless it is for a need it can do
    // without: then that part alone is left out.
    let mut all = starters_of(&of("folders"));
    let notes = all.iter_mut().find(|s| s.id == "notes").unwrap();
    notes.manifest["components"]["more"] = json!({"pin": "notes-more"});
    notes.manifest["runs"]["more"] = json!({"component": "more"});
    assert_eq!(notes.images(versions, "amd64"), None);
    notes.manifest["runs"]["more"]["when"] = json!("assistants");
    assert_eq!(notes.images(versions, "amd64").unwrap().len(), 1);
    let its = chosen(std::iter::once(&*notes), versions, &nothing());
    assert_eq!(its[0].1.len(), 1);

    // Ours stand as they stood, whatever is wrong beside them.
    let beside = of("folders-wrong");
    assert!(!beside.index.problems.is_empty());
    let ours = |all: &[Starter]| {
        let ours = all.iter().filter(|s| s.from == From::Daedalus);
        ours.map(|s| s.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(ours(&starters_of(&beside)), ours(&all));
}
