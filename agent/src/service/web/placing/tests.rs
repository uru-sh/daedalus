//! The decisions behind the page. The order itself is proven between
//! processes in controller/line/tests/orders.rs.
use super::*;
use crate::controller::address::Opened;
use crate::controller::placed::not_here;
use crate::controller::placing::tests::{catalog, with};
use crate::core::status::StatusDocument;
use crate::node::containers::{AppsMemory, ContainerApp, ContainersReport};
use daedalus_plan::document::Who;

fn report(apps: &[&str]) -> ContainersReport {
    let app = |id: &&str| ContainerApp {
        version: None,
        newer: None,
        copy: None,
        id: id.to_string(),
        name: id.to_string(),
        number: 1,
        memory: 0,
        waiting: None,
        stopped: None,
        without: vec![],
        runs: vec![],
        addresses: vec![],
    };
    ContainersReport {
        beside: Vec::new(),
        on: true,
        takes_orders: true,
        problem: None,
        doing: None,
        notes: vec![],
        memory: None,
        apps: apps.iter().map(app).collect(),
        kept: vec![],
        leaves: vec![],
        left: Default::default(),
        can_undo: false,
        last: None,
        memory_free: None,
        disks: None,
        libraries: vec![],
    }
}

pub(super) fn computer(n: u8, name: &str, containers: Option<ContainersReport>) -> Known {
    let status = StatusDocument {
        containers,
        ..Default::default()
    };
    Known {
        node: NodeSummary {
            id: format!("c{n}"),
            public_key: hex::encode([n; 32]),
            os: Some("macos".into()),
            status: Some(status),
            ..crate::api::wire::tests::summary()
        },
        name: name.into(),
        owner: Some(1),
        reached: true,
    }
}

pub(super) fn studio() -> Known {
    computer(1, "studio", Some(report(&[])))
}

pub(super) fn on(id: &str, name: &str, is: Is) -> Placed {
    Placed {
        app: "memos".into(),
        name: "Memos".into(),
        computer: id.into(),
        computer_name: name.into(),
        gone: false,
        reached: true,
        is,
        next: None,
        why: None,
        data: is != Is::Stuck,
        others_wait: false,
        deleting: false,
        sent: true,
        entered: Default::default(),
        mark: "old".into(),
        answers: Answers::new(),
        disks: Default::default(),
        had: (is == Is::Runs).then(Answers::new),
        held: false,
        ended: None,
        opened: None,
        only: None,
    }
}

fn ask(app: &str, values: &[(&str, &str)]) -> PutIn {
    let values = values.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    PutIn {
        app: app.into(),
        computer: "c1".into(),
        values: values.collect(),
        answers: Answers::new(),
        disks: Default::default(),
    }
}

fn why(did: Result<Put, String>) -> String {
    did.err().expect("it was let through")
}

#[test]
fn a_person_picks_a_computer_and_the_app_goes_there() {
    let all = [studio()];
    let Ok(put) = decide(ask("memos", &[]), &catalog(), &all, None, Some(1), false) else {
        panic!("refused")
    };
    assert_eq!(
        (put.app.as_str(), put.on.name.as_str()),
        ("memos", "studio")
    );
    assert_eq!((put.on.key, put.only), (Bytes32([1; 32]), None));
    assert_eq!(put.plan.machine, "studio");
    assert!(put.values.is_empty());
    let nowhere = PutIn {
        computer: "c9".into(),
        ..ask("memos", &[])
    };
    let nowhere = decide(nowhere, &catalog(), &all, None, Some(1), false);
    assert_eq!(why(nowhere), "That is not one of your computers.");
    let nobody = decide(ask("nobody", &[]), &catalog(), &all, None, Some(1), false);
    assert_eq!(why(nobody), "The catalog has no such app.");
    let native = decide(ask("immich", &[]), &catalog(), &all, None, Some(1), false);
    assert!(why(native).starts_with("It needs NixOS"));
}

#[test]
fn an_app_stays_where_it_is() {
    let stays = "It stays there: Daedalus cannot move it yet.";
    let here = catalog().here("memos", true, vec![]);
    let did = decide(ask("memos", &[]), &here, &[studio()], None, Some(1), false);
    assert_eq!(
        why(did),
        format!("Memos is on server, and so is its data. {stays}")
    );
    // Off at the server, with its data there.
    let kept = catalog().here("memos", false, vec![env!("CARGO_MANIFEST_DIR").into()]);
    let did = decide(ask("memos", &[]), &kept, &[studio()], None, Some(1), false);
    assert_eq!(why(did), format!("The data of Memos is on server. {stays}"));
    // To be added there by the next apply.
    let did = decide(
        ask("memos", &[]),
        &catalog(),
        &[studio()],
        None,
        Some(1),
        true,
    );
    assert!(why(did).starts_with("Memos is to be added on server"));
    // Another computer has it, and the home knows nothing of that.
    let all = [studio(), computer(2, "attic", Some(report(&["memos"])))];
    let did = decide(ask("memos", &[]), &catalog(), &all, None, Some(1), false);
    assert_eq!(why(did), format!("Memos runs on attic already. {stays}"));
    // Where it is, it may be put again.
    let all = [computer(1, "studio", Some(report(&["memos"])))];
    let had = Some(on("c1", "studio", Is::Runs));
    assert!(decide(ask("memos", &[]), &catalog(), &all, had, Some(1), false).is_ok());
}

/// Put again where it is, an app keeps its address. Another computer gets it with none.
#[test]
fn an_address_stays_at_its_computer() {
    let all = [studio(), computer(2, "attic", Some(report(&[])))];
    let name = "notes.example.com";
    let who = |computer: &str| {
        let was = on("c1", "studio", Is::Stuck);
        let to = PutIn {
            computer: computer.into(),
            ..ask(&was.app, &[])
        };
        let had = Placed {
            opened: Some(Opened {
                name: name.into(),
                domain: "example.com".into(),
            }),
            ..was
        };
        let put = decide(to, &catalog(), &all, Some(had), Some(1), false);
        let put = put.unwrap_or_else(|why| panic!("{why}"));
        let route = put
            .plan
            .apps
            .values()
            .next()
            .unwrap()
            .route
            .clone()
            .unwrap();
        (route.who, route.name)
    };
    assert_eq!(who("c1"), (Who::Keyed, name.into()));
    assert_eq!(who("c2").0, Who::Devices);
}

#[test]
fn a_disk_is_picked_for_what_people_bring_to_it() {
    let it = on("c1", "studio", Is::Runs).app;
    let catalog = catalog().word(&it, "/resources/files/kind", json!("library"));
    let mut there = report(&[]);
    let own = (40 << 30, 500 << 30);
    let mut ssd = AppsDisk::own("SSD", own);
    ssd.id = Some("ssd".into());
    there.disks = Some(vec![AppsDisk::own("Its own", own), ssd]);
    let all = [computer(1, "studio", Some(there)), attic_of_before()];
    let page = places(&it, &catalog, &all, None, Some(1)).unwrap();
    assert_eq!(page.brings, ["files"], "{:?}", page.cannot);
    let names = |o: &Offered| Some(o.disks.as_ref()?.iter().map(|d| d.name.clone()).collect());
    let names: Vec<Option<Vec<_>>> = page.computers.iter().map(names).collect();
    assert_eq!(names, [Some(vec!["Its own".into(), "SSD".into()]), None]);

    let on_ssd = |computer: &str, disk: Option<&str>| PutIn {
        computer: computer.into(),
        disks: [("files".to_string(), disk.map(String::from))].into(),
        ..ask(&it, &[])
    };
    let put = |p: PutIn, had| decide(p, &catalog, &all, had, Some(1), false);
    let picked = put(on_ssd("c1", Some("ssd")), None).ok().unwrap().disks;
    assert_eq!(picked["files"], "ssd");
    assert!(put(on_ssd("c1", None), None).ok().unwrap().disks.is_empty());
    let why = why(put(on_ssd("c2", Some("ssd")), None));
    assert!(why.starts_with("Update Daedalus on attic first"), "{why}");
    // Put again with nothing said of it.
    let had = Placed {
        disks: picked.clone(),
        ..on("c1", "studio", Is::Runs)
    };
    let again = put(ask(&it, &[]), Some(had)).ok().unwrap();
    assert_eq!(again.disks, picked);
}

fn attic_of_before() -> Known {
    computer(2, "attic", Some(report(&[])))
}

#[test]
fn a_private_app_goes_to_its_owners_computers_alone() {
    let private = catalog().word("memos", "/version", json!(4));
    let private = private.word("memos", "/private", json!(true));
    let someones = "The app is private, and this computer is someone else’s.";
    let mut theirs = studio();
    theirs.owner = Some(2);
    let nobodys = Known {
        owner: None,
        ..studio()
    };
    for k in [&theirs, &nobodys] {
        let all = std::slice::from_ref(k);
        let did = decide(ask("memos", &[]), &private, all, None, Some(1), false);
        assert_eq!(why(did), someones);
    }
    // Who asks is not known: nobody's.
    let did = decide(ask("memos", &[]), &private, &[nobodys], None, None, false);
    assert_eq!(why(did), someones);
    let Ok(put) = decide(
        ask("memos", &[]),
        &private,
        &[studio()],
        None,
        Some(1),
        false,
    ) else {
        panic!("refused")
    };
    assert_eq!(put.only, Some(1));
    // One that is not private goes to any.
    assert!(decide(
        ask("memos", &[]),
        &catalog(),
        &[theirs],
        None,
        Some(1),
        false
    )
    .is_ok());
}

#[test]
fn a_computer_that_cannot_says_why() {
    let because = |k: &Known| why_not(k, None).unwrap_or_default();
    let allow = "studio is not allowed to run apps. Turn that on in Daedalus on studio.";
    assert_eq!(because(&computer(1, "studio", None)), allow);
    let off = ContainersReport {
        on: false,
        ..report(&[])
    };
    assert_eq!(because(&computer(1, "studio", Some(off))), allow);
    let old = ContainersReport {
        takes_orders: false,
        ..report(&[])
    };
    let old = computer(1, "studio", Some(old));
    assert_eq!(because(&old), "Update Daedalus on studio first.");
    let mut windows = studio();
    windows.node.os = Some("windows".into());
    assert_eq!(
        because(&windows),
        "Daedalus does not run apps on Windows yet. It can run models."
    );
    // Away is no reason: it does it when it is back.
    let away = Known {
        reached: false,
        ..studio()
    };
    assert_eq!(why_not(&away, None), None);
}

#[test]
fn what_a_person_enters_is_needed_and_in_no_message() {
    let secrets = json!({
        "database": {"source": "generated", "variable": "POSTGRES_PASSWORD"},
        "key": {"source": "entered", "variable": "MEMOS_KEY"},
        "more": {"source": "entered", "required": false},
    });
    let asks = catalog().word("memos", "/secrets", secrets).word(
        "memos",
        "/runs/memos/secrets",
        json!(["key", "more"]),
    );
    let all = [studio()];
    let needs = "Memos needs MEMOS_KEY. Enter it first.";
    let put = |values: &[(&str, &str)], had| {
        decide(ask("memos", values), &asks, &all, had, Some(1), false)
    };
    assert_eq!(why(put(&[], None)), needs);
    assert_eq!(why(put(&[("key", "  ")], None)), needs);
    let said = [
        put(&[("key", "hunter2\nOTHER=x")], None),
        put(&[("key", "k"), ("more", "hunter2")], None),
        put(&[("other", "hunter2")], None),
        put(&[("key", &"hunter2".repeat(VALUE))], None),
    ];
    for did in said {
        let why = why(did);
        assert!(!why.contains("hunter2"), "{why}");
    }
    let Ok(sent) = put(&[("key", " k=1 "), ("more", "A=1\r\nB=2\r\n")], None) else {
        panic!("refused")
    };
    assert_eq!(sent.values["key"], "MEMOS_KEY=k=1\n");
    assert_eq!(sent.values["more"], "A=1\nB=2\n");
    assert!(!serde_json::to_string(&sent.plan).unwrap().contains("k=1"));
    // The computer has it already: it is not asked for twice.
    let mut had = on("c1", "studio", Is::Runs);
    had.entered = ["key".to_string()].into();
    assert!(put(&[], Some(had)).is_ok());
    // Another computer had it: that one's is not this one's.
    let mut had = on("c2", "attic", Is::Stuck);
    had.entered = ["key".to_string()].into();
    assert_eq!(why(put(&[], Some(had))), needs);
}

/// The computers an app that is nowhere yet, or is `had`, can be on.
fn offered(all: &[Known], had: Option<Placed>) -> AppPlaces {
    places("memos", &catalog(), all, had, Some(1)).unwrap()
}

#[test]
fn an_app_that_was_put_there_before_it_could_be_held_back_says_so() {
    let all = [studio()];
    let app = on("c1", "studio", Is::Runs).app;
    let word = format!("/runs/{app}/withoutInternet");
    let shut = catalog().word(&app, &word, true.into());
    let says = |catalog: &Placing, is, held| {
        let had = Placed {
            held,
            ..on("c1", "studio", is)
        };
        let at = places(&app, catalog, &all, Some(had), Some(1));
        at.unwrap().not_held.unwrap_or_default()
    };
    let open = " says it needs no internet. studio does not hold it back yet.";
    // Its database never needs any, so only that is said where the rest does.
    let database = format!("The part database{open}");
    assert_eq!(says(&catalog(), Is::Runs, false), database);
    assert_eq!(says(&shut, Is::Runs, false), format!("Memos{open}"));
    assert_eq!(says(&shut, Is::Runs, true), "");
    assert_eq!(says(&shut, Is::Off, false), "");
}

#[test]
fn the_page_says_when_the_catalog_has_another_version() {
    let all = [studio()];
    let had = |mark: String| {
        let had = Placed {
            mark,
            ..on("c1", "studio", Is::Runs)
        };
        offered(&all, Some(had))
    };
    let same = catalog()
        .plan("memos", "studio", None, &[], &Answers::new())
        .unwrap();
    assert!(!had(mark(&same, "memos")).newer);
    let old = had("old".into());
    assert!(old.newer);
    assert_eq!(
        (old.there, old.elsewhere, old.cannot.len()),
        (None, None, 0)
    );
    assert!(places("nobody", &catalog(), &all, None, Some(1)).is_none());
}

/// Each computer is asked by what it has: a part that does not fit is off there,
/// and says why. What was answered goes with the app and stays with it.
#[test]
fn an_answer_goes_with_the_app_to_its_computer() {
    let catalog = with("folders-asked", "pictures").here("pictures", false, vec![]);
    let free = |n, name: &str, mb: Option<u64>| {
        let report = ContainersReport {
            memory_free: mb.map(|m| m << 20),
            ..report(&[])
        };
        computer(n, name, Some(report))
    };
    let all = [
        free(1, "studio", Some(4096)),
        free(2, "Old laptop", Some(1024)),
        free(3, "attic", None),
    ];
    let page = |placed| places("pictures", &catalog, &all, placed, Some(1)).unwrap();
    let asks = |p: &AppPlaces| {
        let one = |c: &Offered| (c.questions[0].yes, c.questions[0].why.clone());
        p.computers.iter().map(one).collect::<Vec<_>>()
    };
    let short = "Pictures needs 3 GB of free memory. Old laptop has 1 GB free.";
    assert_eq!(
        asks(&page(None)),
        [(true, None), (false, Some(short.into())), (true, None)]
    );

    let find = |yes| Answers::from([("find".into(), yes)]);
    let put = |answers: Answers, had: Option<Placed>| {
        let asked = PutIn {
            answers,
            ..ask("pictures", &[])
        };
        decide(asked, &catalog, &all, had, Some(1), false)
    };
    let parts = |put: &Put| put.plan.apps["pictures"].runs.len();
    let own = put(Answers::new(), None).ok().unwrap();
    assert_eq!((parts(&own), &own.answers), (2, &find(true)));
    let no = put(find(false), None).ok().unwrap();
    assert_eq!((parts(&no), &no.answers), (1, &find(false)));
    // Put again with nothing said, it is as it was; the page says so too.
    let had = |id: &str| Placed {
        app: "pictures".into(),
        answers: find(false),
        had: Some(find(false)),
        mark: mark(&no.plan, "pictures"),
        ..on(id, "studio", Is::Runs)
    };
    let again = put(Answers::new(), Some(had("c1"))).ok().unwrap();
    assert_eq!(again.answers, find(false));
    assert_eq!(parts(&put(find(true), Some(had("c1"))).ok().unwrap()), 2);
    assert!(!asks(&page(Some(had("c1"))))[0].0);
    let odd = Answers::from([("colour".into(), true)]);
    assert_eq!(why(put(odd, None)), "Pictures does not ask colour.");
}

#[test]
fn a_record_nobody_can_read_turns_no_app_on_here() {
    let there = |now| on("c1", "studio", now);
    let app = there(Is::Runs).app;
    let says = |app: &str, now| not_here(app, Ok(vec![there(now)]));
    assert!(says(&app, Is::Runs).unwrap().contains("on studio"));
    assert_eq!(says(&app, Is::Stuck), None);
    assert_eq!(says("another", Is::Runs), None);
    let unread = not_here(&app, Err("It cannot be read.".into()));
    assert_eq!(unread.as_deref(), Some("It cannot be read."));
}

fn find(yes: bool) -> Answers {
    Answers::from([("find".into(), yes)])
}

/// An answer to a question that the app does not have any more is no other
/// version of it: there would be a button that changes nothing.
#[test]
fn an_answer_nobody_asks_for_any_more_is_no_newer_version() {
    let catalog = with("folders-asked", "pictures").here("pictures", false, vec![]);
    let plan = catalog.plan("pictures", "studio", None, &[], &find(true));
    let mark = mark(&plan.unwrap(), "pictures");
    let newer = |answers: Answers, mark: &str| {
        let had = Placed {
            app: "pictures".into(),
            mark: mark.into(),
            had: Some(answers.clone()),
            answers,
            ..on("c1", "studio", Is::Runs)
        };
        let page = places("pictures", &catalog, &[studio()], Some(had), Some(1));
        page.unwrap().newer
    };
    let renamed = Answers::from([("find".into(), true), ("gone".into(), true)]);
    for answers in [find(true), renamed] {
        assert!(!newer(answers.clone(), &mark), "{answers:?}");
        assert!(newer(answers.clone(), "old"), "{answers:?}");
    }
}

/// A computer says what is free in steps: one that may have enough is asked.
#[test]
fn what_is_free_is_said_in_steps_and_no_yes_is_lost_to_that() {
    let short = |real: u64| {
        let says = (real << 20) - (real << 20) % crate::node::checks::FREE_STEP;
        short_of("Pictures", 2600 << 20, "studio", says).is_some()
    };
    assert_eq!(
        [2600, 2815, 2560, 2559, 1024].map(short),
        [false, false, false, true, true]
    );
}

/// What a yes brings to another computer is of that computer's processor.
#[test]
fn a_yes_for_another_computer_says_what_it_downloads() {
    let catalog = with("folders-asked", "pictures").here("pictures", false, vec![]);
    let says = |arch: Option<&str>| {
        let mut k = studio();
        k.node.arch = arch.map(str::to_owned);
        questions(&catalog, "pictures", &k, None)[0].download
    };
    assert_eq!(
        [Some("arm64"), Some("amd64"), None].map(says),
        [700, 700, 0]
    );
}

/// Only a yes asks for what its part needs entered.
#[test]
fn a_secret_of_a_part_that_is_off_is_not_asked_for() {
    let key = json!({"key": {"source": "entered", "variable": "KEY"}});
    let catalog = with("folders-asked", "pictures")
        .here("pictures", false, vec![])
        .word("pictures", "/secrets", key)
        .word("pictures", "/runs/find/secrets", json!(["key"]));
    let put = |yes, values: &[(&str, &str)], had: Option<Placed>| {
        let asked = PutIn {
            answers: find(yes),
            ..ask("pictures", values)
        };
        decide(asked, &catalog, &[studio()], had, Some(1), false)
    };
    let page = places("pictures", &catalog, &[studio()], None, Some(1)).unwrap();
    assert_eq!(page.asks[0].questions, ["find"]);
    assert_eq!(put(false, &[], None).ok().unwrap().answers, find(false));
    let needs = "Pictures needs KEY. Enter it first.";
    assert_eq!(why(put(true, &[], None)), needs);
    assert!(put(true, &[("key", "x")], None).is_ok());
    let had = Placed {
        app: "pictures".into(),
        answers: find(false),
        had: Some(find(false)),
        ..on("c1", "studio", Is::Runs)
    };
    assert_eq!(why(put(true, &[], Some(had))), needs);
}

/// What is asked, by how the app stands. A yes it runs with, or is to run with,
/// is shown whether it fits or not, and can be taken back; one of an app that
/// is off is judged anew.
#[test]
fn a_yes_that_does_not_fit_can_be_taken_back_while_it_stands() {
    let catalog = with("folders-asked", "pictures").here("pictures", false, vec![]);
    let small = ContainersReport {
        memory_free: Some(1 << 30),
        ..report(&[])
    };
    let small = computer(1, "studio", Some(small));
    let asked = |is, said, had: Option<bool>| {
        let placed = Placed {
            app: "pictures".into(),
            answers: find(said),
            had: had.map(find),
            ..on("c1", "studio", is)
        };
        let q = questions(&catalog, "pictures", &small, Some(&placed)).remove(0);
        (q.yes, q.why.is_some())
    };
    assert_eq!(asked(Is::Coming, true, None), (true, true));
    assert_eq!(asked(Is::Coming, false, None), (false, true));
    // It has that memory already, also while a no is on its way.
    assert_eq!(asked(Is::Runs, true, Some(true)), (true, false));
    assert_eq!(asked(Is::Coming, false, Some(true)), (false, false));
    for is in [Is::Off, Is::Stuck] {
        assert_eq!(asked(is, true, None), (false, true), "{is:?}");
    }
}

/// The record of the home can be behind: what the computer says it runs is
/// what the page shows, else its next "Update" stops or starts a part. Only
/// what it said before its word on the last choice is older than the record.
#[test]
fn an_app_is_shown_with_the_parts_that_run() {
    let catalog = with("folders-asked", "pictures").here("pictures", false, vec![]);
    let shown = |said: bool, parts: &[&str], (status, ended): (Option<&str>, Option<&str>)| {
        let mut there = report(&["pictures"]);
        let run = |name: &&str| crate::node::containers::ContainerRun {
            name: name.to_string(),
            image: "x".into(),
            memory: None,
            running: true,
        };
        there.apps[0].runs = parts.iter().map(run).collect();
        let placed = Placed {
            app: "pictures".into(),
            answers: find(said),
            had: Some(find(said)),
            ended: ended.map(String::from),
            ..on("c1", "studio", Is::Runs)
        };
        let mut k = computer(1, "studio", Some(there));
        k.node.status_at = status.map(String::from);
        let all = [k];
        let page = places("pictures", &catalog, &all, Some(placed.clone()), Some(1)).unwrap();
        let yes = page.computers[0].questions[0].yes;
        assert_eq!(page.placed.unwrap().answers, find(yes));
        // "Update" says no answer: it goes on with those that are shown.
        let update = ask("pictures", &[]);
        let put = decide(update, &catalog, &all, Some(placed), Some(1), false);
        assert_eq!(put.expect("it was refused").answers, find(yes));
        yes
    };
    let (then, later) = (Some("2026-12-31T10:00:00Z"), Some("2026-12-31T10:00:02Z"));
    for at in [(then, None), (later, then)] {
        assert!(shown(true, &["web", "find"], at));
        assert!(shown(false, &["web", "find"], at));
        assert!(!shown(true, &["web"], at));
    }
    for at in [(then, then), (then, later)] {
        assert!(shown(true, &["web"], at));
        assert!(!shown(false, &["web", "find"], at));
    }
}

/// Before the yes: with how much memory an app takes nobody else away on a
/// Mac. The page knows the answers, and asks this with what they need.
#[test]
fn the_page_knows_when_the_other_apps_are_away_for_an_answer() {
    let catalog = with("folders-asked", "pictures").here("pictures", false, vec![]);
    let need = |yes| {
        let plan = catalog.plan("pictures", "mini", None, &[], &find(yes));
        needs_mb(&plan.unwrap().apps["pictures"])
    };
    let (less, more) = (need(false), need(true));
    let said = |apps: &[&str], now: u64, had: u64| {
        let mut containers = report(apps);
        for app in containers.apps.iter_mut().filter(|a| a.id == "pictures") {
            app.memory = had;
        }
        containers.memory = Some(AppsMemory {
            least: 2048,
            most: 24_576,
            now,
            apps: now - 512,
        });
        let all = [computer(1, "studio", Some(containers)), studio()];
        let page = places("pictures", &catalog, &all, None, Some(1)).unwrap();
        assert_eq!(page.computers[1].others_stay, None, "it is no Mac");
        let asks = page.computers[0].questions.iter().map(|q| q.memory);
        assert_eq!((page.memory, asks.sum()), (less, more - less));
        let stay = page.computers[0].others_stay.clone();
        [less, more].map(|mb| stay.as_ref().is_some_and(|s| !s.with(mb)))
    };
    let both = ["pictures", "notes"];
    // It comes: both answers need more than there is.
    assert_eq!(said(&["notes"], 4096, 0), [true, true]);
    assert_eq!(
        said(&["notes"], 24_576, 0),
        [false, false],
        "no more to give"
    );
    // It runs with a no, and then with a yes: another answer goes both ways.
    assert_eq!(said(&both, 4096, less), [false, true]);
    assert_eq!(said(&both, 4096, more), [true, false]);
    assert_eq!(said(&both, 2048, more), [false, false], "it has the least");
    assert_eq!(
        said(&["pictures"], 4096, more),
        [false, false],
        "it is alone"
    );
}
