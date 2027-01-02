use super::*;
use crate::node::containers::tested::on;
use crate::node::containers::AppsMemory;
use daedalus_plan::document::Who;

/// Two of the ones every home offers and the list knows, whichever they are, each
/// of one part, in the order of a set. None in a tree whose folders were taken out.
fn two() -> Option<[&'static str; 2]> {
    let (list, on) = (tested::list(), architecture(&this_computer()));
    let one = |s: &&Starter| {
        s.images(&list, on, &s.asked().none())
            .is_some_and(|all| all.len() == 1)
    };
    let mut ids = can().filter(|s| s.on_server && s.own.is_none()).filter(one);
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

fn of(ids: &BTreeSet<String>, list: &List) -> Chosen<'static> {
    let all = starters().iter().filter(|s| ids.contains(&s.id));
    chosen(all.map(|s| (s, s.asked().none())), list)
}

/// The list is another after a fetch, with no restart between: the next app
/// gets the version it says then, and the page the size of that one.
#[test]
fn an_app_gets_what_the_list_says_then() {
    let Some([one, _]) = two() else { return };
    let of = |list: &List| {
        let plan = plan("Etc/UTC".into(), &of(&[one.into()].into(), list), None).unwrap();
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

/// Another one comes all the same.
#[test]
fn an_app_the_list_lost_stops_no_other() {
    let Some(two) = two() else { return };
    let [lost, other] = two.map(String::from);
    let mut list = List::clone(&tested::list());
    list.things.remove(&lost);
    let its = of(&[lost, other.clone()].into(), &list);
    let plan = plan("Etc/UTC".into(), &its, None).unwrap();
    assert_eq!(plan.apps.into_keys().collect::<Vec<_>>(), [other]);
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
    // One that has no folder any more has no plan.
    for (id, mut had) in had.into_iter().filter(|(id, _)| known(id).is_some()) {
        let set = [id.clone()].into();
        let plan = plan("Etc/UTC".into(), &of(&set, &tested::list()), None).unwrap();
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

#[test]
fn each_app_and_all_of_them_have_a_plan() {
    let ids: Vec<_> = can().map(|s| s.id.clone()).collect();
    let mut sets: Vec<BTreeSet<String>> = ids.iter().map(|i| [i.clone()].into()).collect();
    sets.push(ids.iter().cloned().collect());
    for set in sets {
        let plan = plan("Etc/UTC".into(), &of(&set, &tested::list()), None).unwrap();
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
        room: Some((3 << 30, 100 << 30)),
    });
    assert!(home.server && home.stops.is_none());
    let disks = home.disks.as_ref().unwrap();
    let says = disks[0].says.as_deref();
    assert_eq!(says, Some("Apps have 3 GB left on this disk."));
    let of = |id: &str| home.apps.iter().find(|a| a.id == id).unwrap();
    let (runs, coming) = (of(one), of(other));
    assert_eq!(runs.is, Is::Runs);
    let address = format!("http://{one}.localhost");
    assert_eq!(runs.address.as_ref(), Some(&address));
    assert_eq!(runs.problem, None);
    assert_eq!((coming.is, &coming.address), (Is::Coming, &None));
    assert_eq!(coming.problem.as_deref(), Some("It did not work"));
}

/// It is here, and has `mb`.
fn there(id: &str, mb: u64) -> ContainerApp {
    let app = json!({
        "id": id, "name": id, "memory": mb, "waiting": null, "addresses": [], "runs": [],
    });
    serde_json::from_value(app).unwrap()
}

/// Whether the others are away for each app with a no to all it asks, on a page
/// where these are on their way or here.
fn away(here: &ContainersReport, wanted: &[(&str, Is)]) -> BTreeMap<String, bool> {
    let stands = |(id, is): &(&str, Is)| (id.to_string(), (*is, None));
    let runs = wanted.iter().filter(|(_, is)| *is == Is::Runs);
    let home = page(Stand {
        wanted: wanted.iter().map(stands).collect(),
        answers: &|s| s.asked().none(),
        had: &|_| None,
        picked: &|_| Disks::new(),
        disks: None,
        runs: runs.map(|(id, _)| id.to_string()).collect(),
        doing: None,
        problem: None,
        report: here,
        stops: None,
        server: false,
        address: &|_| None,
    });
    let of = |a: HomeApp| {
        let away = a.others_stay.is_some_and(|s| !s.with(a.memory));
        (a.id, away)
    };
    home.apps.into_iter().map(of).collect()
}

/// Before the yes: a Mac that needs more memory for one more starts the others again.
#[test]
fn an_app_says_that_the_others_are_away_for_it() {
    let Some([one, other]) = two() else { return };
    let mut here = ContainersReport {
        apps: vec![there(one, known(one).unwrap().asked().memory(&no()) / MB)],
        ..ContainersReport::default()
    };
    let said = |here: &ContainersReport| {
        let all = away(here, &[(one, Is::Runs)]);
        (all[one], all[other])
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
    let needs = |id: &str| {
        let s = known(id).unwrap();
        s.asked().memory(&s.asked().none()) / MB
    };
    let mut here = ContainersReport {
        apps: vec![there("here", 1)],
        ..ContainersReport::default()
    };
    let mut memory = AppsMemory::of(8 << 30);
    memory.apps = memory.least - 512 - needs(other);
    here.memory = Some(memory);
    assert!(!away(&here, &[])[other]);
    assert!(away(&here, &[(one, Is::Coming)])[other]);
    // Once it is there it is among what the apps have.
    here.apps.push(there(one, needs(one)));
    assert!(!away(&here, &[(one, Is::Coming)])[other]);
    assert!(!away(&here, &[(one, Is::Runs)])[other]);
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
    let dir = std::env::temp_dir().join(format!("first-apps-{}", crate::util::mint_id()));
    let homes = crate::controller::homes::Homes::new(&dir, crate::controller::homes::plainly);
    let all = placing(&Places::open(&dir, homes, |_| Ok(None))).unwrap();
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

/// An address is in the plan of its app, on the first computer as on another, and
/// an app that is offered one always gets a plan with it.
#[test]
fn an_app_with_an_address_is_open_to_its_key_by_its_own_computer() {
    let dir = std::env::temp_dir().join(format!("first-apps-{}", crate::util::mint_id()));
    let homes = crate::controller::homes::Homes::new(&dir, crate::controller::homes::plainly);
    let all = placing(&Places::open(&dir, homes, |_| Ok(None))).unwrap();
    let address = Opened {
        name: "it.example.com".into(),
        domain: "example.com".into(),
    };
    let opens = can().filter(|s| for_an_address(&s.id).unwrap().1);
    let opens: Vec<_> = opens.collect();
    assert!(!opens.is_empty());
    for s in opens {
        let id = s.id.as_str();
        let its = chosen(std::iter::once((s, no())), &tested::list());
        let here = plan("Etc/UTC".into(), &its, Some(&address)).unwrap();
        let there = all.plan_at(id, "studio", None, &[], &no(), Some(&address));
        for (plan, own) in [(here, MACHINE), (there.unwrap(), "studio")] {
            let route = plan.apps[id].route.as_ref().unwrap();
            assert_eq!(
                (route.name.as_str(), route.who),
                ("it.example.com", Who::Keyed),
                "{id}"
            );
            let door = route.door.as_deref().unwrap_or(own);
            assert_eq!(door, own, "{id}: by its own computer");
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
    let its = chosen(std::iter::once((notes, no())), &tested::list());
    let plan = plan("Etc/UTC".into(), &its, None).unwrap();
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
    let its = chosen(std::iter::once((&*notes, no())), versions);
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

/// It runs with these parts.
fn runs(parts: &[&str]) -> ContainerApp {
    let run = |part: &&str| json!({"name": part, "image": "here", "running": true});
    let app = json!({
        "id": "pictures", "name": "Pictures", "version": "2.0.1", "waiting": null,
        "addresses": [], "runs": parts.iter().map(run).collect::<Vec<_>>(),
    });
    serde_json::from_value(app).unwrap()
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
        let its = chosen(std::iter::once((&s, answers.clone())), &list);
        let plan = plan("Etc/UTC".into(), &its, None).unwrap();
        assert_eq!(plan.apps["pictures"].runs.keys().collect::<Vec<_>>(), parts);
        assert!(plan.apps["pictures"].folders.contains_key("found"));
        let app = &runs(parts);
        assert_eq!(s.had(app), *answers);
    }
}

/// A part that comes later is of the version the others run, not of the newest.
#[test]
fn a_part_that_comes_later_is_of_the_same_version() {
    let mut s = pictures();
    let (yes, no) = (s.asked().whole(|_| Some(true)), s.asked().none());
    let of = |s: &Starter, answers: &Answers, had: &BTreeMap<String, String>| {
        let its = chosen(std::iter::once((s, answers.clone())), &tested::list());
        let mut plan = plan("Etc/UTC".into(), &its, None).unwrap();
        s.stays(&mut plan, had, architecture(&this_computer()));
        crate::node::containers::images(&plan.apps["pictures"])
    };
    let none = BTreeMap::new();
    let (had, whole) = (of(&s, &no, &none), of(&s, &yes, &none));
    // Its folder says a newer version since.
    let mut list = List::clone(s.own.as_deref().unwrap());
    for thing in list.things.values_mut() {
        let before = thing.now.clone();
        thing.now.version = "3.0.0".into();
        let digest = |b: &mut Build| b.digest = b.digest.replace(['3', '4', '5', '6'], "7");
        thing.now.builds.values_mut().for_each(digest);
        thing.before.insert(0, before);
    }
    s.own = Some(Arc::new(list));
    assert_ne!(of(&s, &yes, &none), whole);
    assert_eq!(of(&s, &yes, &had), whole);
    assert_eq!(of(&s, &no, &whole), had);
}

#[test]
fn a_yes_that_does_not_fit_is_said_and_stands_at_no() {
    let s = pictures();
    let own = s.asked().whole(|_| None);
    let no = s.asked().none();
    let list = tested::list();
    let ask = |is: Is, mb: u64, now: &Answers, had: Option<&Answers>| {
        let mut here = Here::plenty();
        here.memory_for_apps = Some(mb * MB);
        let mut all = questions(&s, &here, (is, now, had), (&list, 0), true);
        assert_eq!(all.len(), 1);
        all.remove(0)
    };
    let fits = ask(Is::Off, 4000, &own, None);
    assert_eq!((fits.yes, fits.memory, fits.download), (true, 2048, 700));
    assert_eq!(fits.why, None);
    let not = ask(Is::Off, 1000, &own, None);
    let why = not.why.unwrap();
    assert!(
        !not.yes && why.starts_with("Pictures needs 3 GB of free memory."),
        "{why}"
    );
    // It runs without: only what a yes takes beside that is asked.
    assert_eq!(ask(Is::Runs, 2100, &no, Some(&no)).why, None);
    // It runs with it, and nothing is free: that is no reason against it.
    let had = ask(Is::Runs, 0, &own, Some(&own));
    assert!(had.yes && had.why.is_none());
    // A yes that did not get there can be taken back.
    for had in [Some(&no), None] {
        let waits = ask(Is::Coming, 1000, &own, had);
        assert!(waits.yes && waits.why.is_some());
    }
    // One that did not start is asked like a new one.
    assert!(!ask(Is::Stuck, 1000, &own, None).yes);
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
    // It comes with it, and nothing of it is there yet.
    assert_eq!(kept(&yes, None, "pictures"), 0);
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
    let asks = |server| {
        questions(
            &s,
            &Here::plenty(),
            (Is::Off, &yes, None),
            (&list, 0),
            server,
        )
    };
    assert_eq!(
        (asks(false)[0].yes, &asks(false)[0].why),
        (false, &Some(why))
    );
    assert!(asks(true)[0].yes);
    // Asked for either way, it is the app that is stopped elsewhere.
    s.manifest["runs"]["pictures"]["secrets"] = json!(["key"]);
    assert_eq!(s.stuck(&yes, false), None);
}
