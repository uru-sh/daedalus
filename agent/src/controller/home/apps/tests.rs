use super::whose::{older, theirs, WERE_OURS};
use super::*;
use crate::node::containers::tested::on;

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

fn no() -> Answers {
    Answers::new()
}

#[test]
fn a_pick_is_kept_once_beside_what_was_there() {
    let Some([one, other]) = two() else { return };
    let dir = site();
    let at = dir.as_path();
    assert!(picked(at).unwrap().is_empty());
    pick(at, other, &no()).unwrap();
    let first = std::fs::read(at.join("modules.json")).unwrap();
    pick(at, other, &no()).unwrap();
    assert_eq!(std::fs::read(at.join("modules.json")).unwrap(), first);
    pick(at, one, &no()).unwrap();
    let ids: Vec<_> = picked(at).unwrap().into_iter().collect();
    assert_eq!(ids, [one, other]);
    // It says whose it is.
    assert_eq!(modules(at).unwrap()["modules"][one]["from"], "daedalus");
    // Nothing that is not offered, and no path.
    for bad in ["nobody", "../x", ""] {
        assert!(pick(at, bad, &no()).is_err(), "{bad}");
    }
    // A record cut short is not taken for "nothing was picked".
    std::fs::write(at.join("modules.json"), "{\"modules\": {").unwrap();
    assert!(picked(at).is_err() && pick(at, one, &no()).is_err());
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
        &|s| s.asked().none(),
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
        let images = known(one)
            .unwrap()
            .images(list, architecture, &no())
            .unwrap();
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
    let (_, its, _) = images.iter().find(|(s, ..)| s.id == *lost).unwrap();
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
            let images = s.images(&list, processor, &no()).expect("a tested version");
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
        settings: json!({}),
        applied: json!({}),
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
    let list = tested::list();
    let unfit = |here: &Here, list: &List, server| unfit(s, here, (&no(), None), (list, 0), server);
    let mut empty = List::clone(&list);
    empty.things.clear();
    let none = unfit(&here, &empty, true).unwrap();
    assert!(none.contains("no build"), "{none}");
    assert!(unfit(&here, &list, false).is_some());
    assert_eq!(unfit(&here, &list, true), None);
    here.disk = Some(1);
    assert!(unfit(&here, &list, true).is_some());
}

#[test]
fn each_app_can_go_to_another_computer() {
    let all = placing().unwrap();
    for id in can().map(|s| s.id.as_str()) {
        assert_eq!(all.cannot(id), Vec::<String>::new(), "{id}");
        assert!(all.apps[id].asks().is_empty(), "{id}");
        let plan = all.plan(id, "studio", None, &[], &no()).unwrap();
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
        (
            notes.name.as_str(),
            notes.asked().memory(&no()) / MB,
            notes.on_server
        ),
        ("Notes", 128, false)
    );
    assert!(notes.does.starts_with("Keeps what you write"));
    let its = chosen(std::iter::once(notes), &tested::list(), &nothing(), &|_| {
        no()
    });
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
    assert_eq!(notes.images(versions, "amd64", &no()), None);
    notes.manifest["runs"]["more"]["when"] = json!("assistants");
    assert_eq!(notes.images(versions, "amd64", &no()).unwrap().len(), 1);
    let its = chosen(std::iter::once(&*notes), versions, &nothing(), &|_| no());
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

/// The test folder's app with a part that a person says yes or no to.
fn pictures() -> Starter {
    let mut all = starters_of(&read("folders-asked", &[]));
    let at = all.iter().position(|s| s.id == "pictures").unwrap();
    all.swap_remove(at)
}

/// What runs of it on this computer: these parts, of one version.
fn runs(parts: &[&str]) -> ContainersReport {
    let run = |part: &&str| json!({"name": part, "image": "here", "running": true});
    let app = serde_json::from_value(json!({
        "id": "pictures", "name": "Pictures", "version": "2.0.1", "waiting": null,
        "addresses": [], "runs": parts.iter().map(run).collect::<Vec<_>>(),
    }));
    ContainersReport {
        apps: vec![app.unwrap()],
        ..nothing()
    }
}

#[test]
fn an_answer_says_which_parts_come_and_what_runs_says_what_was_answered() {
    let s = pictures();
    assert_eq!(s.cannot, None);
    let find = |yes| Answers::from([("find".into(), yes)]);
    let (yes, no) = (find(true), find(false));
    assert_eq!(s.asked().whole(|_| None), yes);
    assert_eq!(
        (s.asked().memory(&yes) / MB, s.asked().memory(&no) / MB),
        (2560, 512)
    );
    let list = tested::list();
    for (answers, parts) in [(&yes, &["find", "pictures"][..]), (&no, &["pictures"])] {
        let its = chosen(std::iter::once(&s), &list, &nothing(), &|_| answers.clone());
        let plan = plan("Etc/UTC".into(), &its).unwrap();
        assert_eq!(plan.apps["pictures"].runs.keys().collect::<Vec<_>>(), parts);
        assert!(plan.apps["pictures"].folders.contains_key("found"));
        let app = &runs(parts).apps[0];
        assert_eq!(s.had(app), *answers);
        assert!(s.is_as(app, answers));
        assert!(!s.is_as(app, if answers == &yes { &no } else { &yes }));
    }
}

/// A part that comes later is of the version the others run, not of the newest.
#[test]
fn a_part_that_comes_later_is_of_the_same_version() {
    let mut s = pictures();
    let mut list = List::clone(s.own.as_deref().unwrap());
    let find = list.things.get_mut("pictures-find").unwrap();
    let mut newest = find.now.clone();
    newest.version = "3.0.0".into();
    newest.from = Some("docker.io/example/find:3.0.0".into());
    find.before
        .insert(0, std::mem::replace(&mut find.now, newest));
    s.own = Some(Arc::new(list));
    let yes = s.asked().whole(|_| Some(true));
    let of = |here: &ContainersReport| {
        let its = chosen(std::iter::once(&s), &tested::list(), here, &|_| yes.clone());
        its[0].1["pictures-find"].clone()
    };
    assert!(of(&nothing()).contains("find:3.0.0@"), "{}", of(&nothing()));
    assert!(of(&runs(&["pictures"])).contains("find:2.0.1@"));
}

#[test]
fn a_yes_that_does_not_fit_is_said_and_stands_at_no() {
    let s = pictures();
    let own = s.asked().whole(|_| None);
    let no = s.asked().none();
    let list = tested::list();
    let ask = |mb: u64, now: &Answers, had: Option<&Answers>| {
        let mut here = Here::plenty();
        here.memory_for_apps = Some(mb * MB);
        let mut all = questions(&s, &here, (now, had), (&list, 0), true);
        assert_eq!(all.len(), 1);
        all.remove(0)
    };
    let fits = ask(4000, &own, None);
    assert_eq!((fits.yes, fits.memory, fits.download), (true, 2048, 700));
    assert_eq!(fits.why, None);
    let not = ask(1000, &own, None);
    let why = not.why.unwrap();
    assert!(
        !not.yes && why.starts_with("Pictures needs 3 GB of free memory."),
        "{why}"
    );
    // It runs without: only what a yes takes beside that is asked.
    assert_eq!(ask(2100, &no, Some(&no)).why, None);
    // It runs with it, and nothing is free: that is no reason against it.
    let had = ask(0, &own, Some(&own));
    assert!(had.yes && had.why.is_none());
    // A yes that did not get there can be taken back.
    let waits = ask(1000, &own, Some(&no));
    assert!(waits.yes && waits.why.is_some());
}

/// While a yes is on its way its memory is not there yet: its own question
/// counts what runs, and those of other apps what it will take.
#[test]
fn a_yes_on_its_way_is_counted_once() {
    let s = pictures();
    let (yes, no) = (s.asked().whole(|_| Some(true)), s.asked().none());
    let kept = |will: &Answers, had: Option<&Answers>, of: &str| {
        let (will, had) = (|_: &Starter| will.clone(), |_: &Starter| had.cloned());
        asking::kept(std::iter::once(&s), &will, &had, of) / MB
    };
    assert_eq!(kept(&yes, Some(&no), "pictures"), 512);
    assert_eq!(kept(&yes, Some(&no), "another"), 2560);
    // On its way out it is still there.
    assert_eq!(kept(&no, Some(&yes), "pictures"), 2560);
    assert_eq!(kept(&no, Some(&yes), "another"), 2560);
    assert_eq!(kept(&yes, None, "another"), 2560);
}

/// What only a yes needs entered stops the yes and not the app.
#[test]
fn a_yes_that_needs_a_secret_is_shut_where_none_can_be_entered() {
    let mut s = pictures();
    s.manifest["secrets"] = json!({"key": {"source": "entered", "variable": "KEY"}});
    s.manifest["runs"]["find"]["secrets"] = json!(["key"]);
    let (yes, no) = (s.asked().whole(|_| Some(true)), s.asked().none());
    assert_eq!(s.stuck(&no, false), None);
    let why = s.stuck(&yes, false).unwrap();
    assert!(why.contains("KEY"), "{why}");
    let list = tested::list();
    let asks = |server| questions(&s, &Here::plenty(), (&yes, None), (&list, 0), server);
    assert_eq!(
        (asks(false)[0].yes, &asks(false)[0].why),
        (false, &Some(why))
    );
    assert!(asks(true)[0].yes);
    // Asked for either way, it is the app that is stopped elsewhere.
    s.manifest["runs"]["pictures"]["secrets"] = json!(["key"]);
    assert_eq!(s.stuck(&yes, false), None);
}
