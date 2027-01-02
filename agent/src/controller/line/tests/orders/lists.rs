//! The rules of the list that keep an app from running twice and its data from
//! being lost.

use super::*;
use crate::list::{Answer, Line, List, Wants, ANSWER};

static ASKED: AtomicUsize = AtomicUsize::new(0);

/// Says a list and gives the last word on it.
pub fn by_hand(
    registry: &Registry,
    keys: &Keys,
    on: &Computer,
    number: &str,
    by: &str,
    apps: &[&str],
) -> String {
    let by = match by {
        "home" => keys.forward().clone(),
        seed => Identity::from_seed(hex::decode(seed).unwrap().try_into().unwrap()),
    };
    let number = number.parse().unwrap();
    // `notes=5`: its line is of the list 5; `-notes=5`: that one ended it;
    // `notes=5@7`: its home has the number 7 and not 2.
    let its = |app: &&str| {
        let (app, since) = app.split_once('=').unwrap();
        let (since, home) = since.split_once('@').unwrap_or((since, "2"));
        let wants = match app.starts_with('-') {
            true => Wants::Gone,
            false => Wants::Plan(serde_json::to_value(notes(app, &on.name)).unwrap()),
        };
        let app = app.trim_start_matches('-');
        Line {
            thing: homes::thing(app),
            home: home.parse().unwrap(),
            since: since.parse().unwrap(),
            wants,
            forget: false,
            had: None,
            disks: Default::default(),
        }
    };
    let value = |app: &&str| {
        let app = app.split_once('=').unwrap().0;
        (app.to_string(), [("key".into(), VALUE.into())].into())
    };
    let list = List {
        home: Bytes32(*by.public_key().as_bytes()),
        computer: on.key,
        number,
        heard: 0,
        lines: apps.iter().map(its).collect(),
        values: apps.iter().map(value).collect(),
    };
    let mut sock = talk_to(registry, on, talk::LIST);
    writeln!(sock, "{}", list.sign(&by).unwrap()).unwrap();
    loop {
        let text = line(&mut sock, ANSWER, Duration::from_secs(30)).unwrap();
        let answer: Answer = serde_json::from_str(&text).unwrap();
        if answer.goes_on() {
            continue;
        }
        let why = answer.why.map(|w| format!("{:?}", w.word));
        let seen = answer.seen.iter().map(|s| format!(" {} {:?}", s.of, s.is));
        // The harness says a thing once, so the same answer is made another.
        let nth = ASKED.fetch_add(1, Ordering::SeqCst);
        return format!(
            "{nth}: {number} {}{}",
            why.unwrap_or_default(),
            seen.collect::<String>()
        );
    }
}

/// The first computer, which keeps the home by itself.
pub fn first(world: &World, more: &[(&str, &str)]) -> Side {
    let own = world.dir.join("home/own/containers");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("on"), "").unwrap();
    let all: Vec<_> = more.iter().copied().chain([("OWN", "1")]).collect();
    world.process("home", "home", &world.home, &world.at(), &all)
}

/// What the first computer keeps of an app, which has no value to enter.
fn here(app: &str) -> String {
    kept(app).replace(&format!(",{app}/key"), "")
}
fn here_up() -> String {
    up("notes", 1).replace(",notes/key", "")
}

fn quiet(secs: u64) {
    std::thread::sleep(Duration::from_secs(secs));
}

/// The home's own computer gets its app like any other: cut anywhere, it is
/// there once, and what a person takes off there stays away.
#[test]
fn the_first_computer_cut_at_any_step_has_its_app_once() {
    let case = |n: usize| {
        let world = World::new("cut-own");
        let mut home = first(&world, &[("STEP", &n.to_string())]);
        let _ = writeln!(home.tell, "here notes");
        let until = Instant::now() + Duration::from_secs(60);
        let mut fell = false;
        while !home.is("own", "notes Runs ;") {
            assert!(Instant::now() < until, "step {n}: {:?}", home.all("own"));
            if home.child.try_wait().unwrap().is_some() {
                assert!(!fell, "it fell twice");
                fell = true;
                home = first(&world, &[]);
                home.wait("answers", "yes", 30);
                let said = std::fs::read_to_string(world.dir.join("home/placed.json"));
                if !said.unwrap_or_default().contains("notes") {
                    home.tell("here notes");
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        has(&home, APPS, &here("notes"), 5);
        has(&home, APPS, "runs daedalus-notes.dbx", 5);
        fell
    };
    // Some at a time, until one is past the end.
    let past = (0..).step_by(6).find(|from| {
        let all = std::thread::scope(|s| {
            let all = (*from..from + 6).map(|n| s.spawn(move || case(n)));
            let all: Vec<_> = all.collect();
            all.into_iter()
                .map(|t| t.join().unwrap())
                .collect::<Vec<_>>()
        });
        all.contains(&false)
    });
    assert!(past > Some(6), "{past:?}");
}

#[test]
fn what_is_taken_off_at_the_first_computer_stays_away() {
    let world = World::new("own-off");
    let mut home = first(&world, &[]);
    home.tell("here notes");
    home.wait("own", "notes Runs ;", 30);
    home.wait(APPS, &here_up(), 5);
    // Picked twice it is started once.
    home.tell("here notes");
    quiet(3);
    home.wait("own", "notes Runs ;", 10);
    home.wait(APPS, &here_up(), 5);
    home.tell("takes_off notes");
    nothing_there(&home);
    home.wait("own", "", 10);
    home.kill();
    let mut home = first(&world, &[]);
    home.wait("answers", "yes", 30);
    quiet(4);
    nothing_there(&home);
    home.tell("here notes");
    home.wait("own", "notes Runs ;", 30);
}

/// Its folder is gone from the home: the app stops, and what it kept stays. One
/// that somebody put there without the home is not the home's to stop.
#[test]
fn an_app_whose_folder_is_gone_stops_and_keeps_its_data() {
    let world = World::new("own-gone");
    let mut home = first(&world, &[]);
    home.tell("by_hand mine");
    has(&home, APPS, "runs daedalus-mine.db", 10);
    // The harness says of each name with `gone` that its folder is not there,
    // which is looked at when the home starts.
    quiet(3);
    home.tell("here gone-notes");
    home.wait("own", "gone-notes Runs ;", 30);
    home.tell("here gone-clock");
    home.wait("own", "gone-clock Runs ;gone-notes Runs ;", 30);
    home.kill();
    // Of the other one it had not heard yet that it runs.
    let file = world.dir.join("home/placed.json");
    let mut kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    kept[APPS]["gone-clock"]["done"] = 0.into();
    std::fs::write(&file, kept.to_string()).unwrap();
    let home = first(&world, &[]);
    home.wait("answers", "yes", 30);
    let started = Instant::now();
    let ends = |home: &Side| {
        let all = home.all(APPS);
        let last = all.last().cloned().unwrap_or_default();
        let (runs, keeps) = last.split_once(" folders ").unwrap_or_default();
        !runs.contains("gone-")
            && runs.contains("daedalus-mine.web")
            && keeps.contains("/gone-notes/data")
    };
    while !ends(&home) {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{:?}",
            home.all(APPS)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    quiet(3);
    assert!(ends(&home), "{:?}", home.all(APPS));
    // It heard that the last one is gone, and is not told again and again.
    let kept = std::fs::read(&file).unwrap();
    let kept: serde_json::Value = serde_json::from_slice(&kept).unwrap();
    let list = &kept["lists"]["first"];
    assert_eq!(list["done"], list["number"]);
}

#[test]
fn a_list_counts_once_and_an_older_one_changes_nothing() {
    let (world, mut home, a, node) = two("list-number");
    let studio = on(&a, "studio");
    let mut list = |with: &str| {
        let before = home.all("listed").len();
        home.tell(&format!("list {studio} {with}"));
        let said = home.answer("listed", before, 30);
        said.split_once(": ").unwrap().1.to_string()
    };
    let stranger = hex::encode(*one().seed());
    assert_eq!(list(&format!("100 {stranger} notes=100")), "100 Stranger");
    assert!(node.is(APPS, NOTHING));
    assert_eq!(list("100 home notes=100"), "100  100 Runs");
    runs_there(&node);
    // Again, and one from before: that would take the app off.
    assert_eq!(list("100 home notes=100"), "100  100 Runs");
    assert_eq!(list("99 home"), "99 Old 100 Runs");
    // A newer list with the same line starts nothing.
    assert_eq!(list("101 home notes=100@7"), "101  100 Runs");
    // An older home knows a lower number, and that is not taken.
    assert_eq!(number_there(&world, "a"), 7);
    assert_eq!(list("102 home notes=100"), "102  100 Runs");
    assert_eq!(number_there(&world, "a"), 7);
    assert!(node.is(APPS, &up("notes", 1)), "{:?}", node.all(APPS));
    // Nor does one that does not name it stop it, nor one that ended it before
    // it was put there.
    assert_eq!(list("103 home"), "103  100 Runs");
    assert_eq!(list("104 home -notes=99"), "104  100 Runs");
    assert!(node.is(APPS, &up("notes", 1)), "{:?}", node.all(APPS));
    // One that says it is over does. Its data stays.
    list("105 home -notes=105");
    node.wait(APPS, &format!("runs  {}", kept("notes")), 10);
    // One that did not start is no news in the next list, whatever changed there.
    let lacks = world.dir.join("a/containers/lacks");
    std::fs::write(&lacks, "memory").unwrap();
    assert_eq!(list("106 home notes=106"), "106  106 Stuck");
    std::fs::write(&lacks, "").unwrap();
    assert_eq!(list("107 home notes=106"), "107  106 Stuck");
    assert_eq!(list("108 home notes=108@7"), "108  108 Runs");
}

/// One that waits for the internet is tried again when it is said again, and an
/// older line does not end it.
#[test]
fn a_line_that_waits_for_the_internet_is_said_again() {
    let (world, mut home, a, node) = two("list-waits");
    let studio = on(&a, "studio");
    let mut list = |with: &str| {
        let before = home.all("listed").len();
        home.tell(&format!("list {studio} {with}"));
        let said = home.answer("listed", before, 30);
        said.split_once(": ").unwrap().1.to_string()
    };
    let lacks = world.dir.join("a/containers/lacks");
    std::fs::write(&lacks, "internet").unwrap();
    assert_eq!(list("100 home notes=100"), "100  100 Coming");
    assert_eq!(list("101 home -notes=99"), "101  100 Coming");
    std::fs::write(&lacks, "").unwrap();
    assert_eq!(list("102 home notes=100"), "102  100 Runs");
    runs_there(&node);
}

/// The home's record is gone, or an old one is back: what it does not know any
/// more runs on.
#[test]
fn a_home_that_lost_its_record_stops_nothing() {
    let (world, mut home, a, node) = two("list-lost");
    let studio = on(&a, "studio");
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
    let file = world.dir.join("home/placed.json");
    let old = std::fs::read(&file).unwrap();
    home.tell(&format!("put clock {studio}"));
    has(&home, "placed", "clock Runs", 30);
    let runs_on = |apps: &[&str]| {
        quiet(3);
        let last = node.all(APPS).last().cloned().unwrap();
        for app in apps {
            assert!(
                last.contains(&format!("daedalus-{app}.web")),
                "{app}: {last}"
            );
        }
    };
    home.kill();
    std::fs::remove_file(&file).unwrap();
    let mut home = world.home();
    home.tell(&format!("version {studio} {NEW}"));
    home.tell(&format!("put diary {studio}"));
    has(&home, "placed", "diary Runs", 40);
    runs_on(&["notes", "clock", "diary"]);
    home.kill();
    std::fs::write(&file, old).unwrap();
    let mut home = world.home();
    home.tell(&format!("version {studio} {NEW}"));
    home.tell(&format!("put radio {studio}"));
    has(&home, "placed", "radio Runs", 40);
    runs_on(&["notes", "clock", "diary", "radio"]);
}

/// The same at the home's own computer.
#[test]
fn a_home_that_lost_its_record_stops_nothing_at_its_own_computer() {
    let world = World::new("own-lost");
    let mut home = first(&world, &[]);
    home.tell("here notes");
    home.wait("own", "notes Runs ;", 30);
    home.kill();
    std::fs::remove_file(world.dir.join("home/placed.json")).unwrap();
    let mut home = first(&world, &[]);
    home.wait("answers", "yes", 30);
    home.tell("here diary");
    home.wait("own", "diary Runs ;", 30);
    quiet(3);
    has(&home, APPS, "daedalus-diary.web", 1);
    has(&home, APPS, "daedalus-notes.web", 1);
}

/// A record from before the app was given up here and put on another computer:
/// it does not start here again, with no data. The app asks for nothing, so no
/// missing value stops it by luck.
#[test]
fn an_old_record_starts_no_app_a_second_time() {
    let (world, mut home, a, node) = two("list-twice");
    let (b, studio) = (one(), on(&a, "studio"));
    let laptop = on(&b, "laptop");
    home.tell(&format!("put notes {studio} plain"));
    home.wait("placed", RUNS, 30);
    let file = world.dir.join("home/placed.json");
    let old = std::fs::read(&file).unwrap();
    // It leaves the home, and stops its copy when it is back.
    home.tell(&format!("known {laptop}"));
    has(&home, "placed", "notes Runs data+gone", 10);
    home.tell("forget notes");
    home.wait("placed", "", 5);
    home.tell(&format!("known {studio} {laptop}"));
    has(&node, APPS, "runs  folders /d", 40);
    // The computer says how it is every two seconds.
    quiet(4);
    let mut other = world.node("b", &b, &world.at());
    other.tell("apps_on -");
    other.wait("way", "direct", 30);
    home.tell(&format!("version {laptop} {NEW}"));
    home.tell(&format!("put notes {laptop} plain"));
    home.wait("placed", RUNS, 40);
    home.kill();
    std::fs::write(&file, old).unwrap();
    let mut home = world.home();
    home.tell(&format!("version {studio} {NEW}"));
    home.tell(&format!("put diary {studio} plain"));
    has(&home, "placed", "diary Runs", 40);
    quiet(3);
    // The home hears that it is not there, instead of what its record says.
    has(
        &home,
        "placed",
        "notes Stuck data It is not there any more",
        5,
    );
    let last = node.all(APPS).last().cloned().unwrap();
    assert!(!last.contains("daedalus-notes."), "{last}");
    has(&other, APPS, "daedalus-notes.web", 1);
}

/// What it cannot read it says, and changes nothing.
#[test]
fn a_computer_that_cannot_read_its_record_does_nothing() {
    let (world, mut home, a, node) = two("list-unread");
    let studio = on(&a, "studio");
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
    node.kill();
    let file = world.dir.join("a/containers/orders.json");
    let was = std::fs::read(&file).unwrap();
    std::fs::write(&file, "{").unwrap();
    let node = world.node("a", &a, &world.at());
    node.wait("way", "direct", 30);
    home.tell("delete notes");
    has(&home, "placed", "cannot be read", 20);
    has(&home, "placed", "notes Leaving data", 1);
    has(&node, APPS, "runs daedalus-notes.db", 5);
    assert_eq!(std::fs::read(&file).unwrap(), b"{");
    node.kill();
    std::fs::write(&file, was).unwrap();
    let _node = world.node("a", &a, &world.at());
    home.wait("placed", "", 70);
}

/// Taken off there while the home had something else to say: the person who was
/// at the computer has the last word, once.
#[test]
fn what_a_person_did_there_wins_over_a_list_that_did_not_know_it() {
    let (world, mut home, a, mut node) = two("list-here");
    let studio = on(&a, "studio");
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
    home.kill();
    node.tell("takes_off notes");
    nothing_there(&node);
    node.kill();
    let mut home = world.home();
    home.tell(&format!("put notes {studio}"));
    has(&home, "placed", "notes Coming", 5);
    let node = world.node("a", &a, &world.at());
    home.wait("placed", "", 40);
    nothing_there(&node);
    // Now the home knows, and a new choice is one.
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
}

/// What did not start is not tried again by itself, whoever starts anew.
#[test]
fn a_line_that_is_stuck_waits_for_a_person() {
    let (world, mut home, a, mut node) = two("list-stuck");
    let studio = on(&a, "studio");
    node.tell("lacks memory");
    quiet(1);
    home.tell(&format!("put notes {studio}"));
    has(&home, "placed", "notes Stuck", 30);
    std::fs::write(world.dir.join("a/containers/lacks"), "").unwrap();
    node.kill();
    home.kill();
    let mut home = world.home();
    let node = world.node("a", &a, &world.at());
    node.wait("way", "direct", 30);
    // Another app is another list, with the same line for this one.
    home.tell(&format!("put diary {studio}"));
    has(&home, "placed", "diary Runs data", 40);
    has(&home, "placed", "notes Stuck", 1);
    assert!(!node.all(APPS).last().unwrap().contains("daedalus-notes"));
    home.tell(&format!("put notes {studio}"));
    has(&home, "placed", "notes Runs data", 30);
}

/// The computer is another person's now, so a private app waits. The others
/// there do not wait with it, and it hears nothing of the private one.
#[test]
fn a_private_app_that_waits_holds_up_no_other() {
    let (world, mut home, a, node) = two("list-private");
    let studio = on(&a, "studio");
    home.tell(&format!("put clock {studio}"));
    has(&home, "placed", "clock Runs", 30);
    node.kill();
    home.tell(&format!("put notes {studio} private"));
    has(&home, "placed", "notes Coming", 10);
    home.tell(&format!("known {}", on(&a, "bob-studio")));
    let node = world.node("a", &a, &world.at());
    node.wait("way", "direct", 30);
    home.tell("delete clock");
    // Alone, not marked as sent, and the page says why.
    let started = Instant::now();
    let waits = |l: &String| l.starts_with("notes Coming  This app is private");
    while !home.all("placed").last().is_some_and(waits) {
        assert!(
            started.elapsed() < Duration::from_secs(40),
            "{:?}",
            home.all("placed")
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    nothing_there(&node);
    let there = std::fs::read_to_string(world.dir.join("a/containers/orders.json"));
    assert!(!there.unwrap().contains("notes"));
    // Theirs again, it is in a new list, for the computer took one without it.
    home.tell(&format!("known {studio}"));
    home.wait("placed", RUNS, 40);
    node.wait(APPS, &up("notes", 1).replace("made 1", "made 2"), 5);
}

/// It was put somewhere else since: the choice from before does not take it
/// from there.
#[test]
fn a_choice_from_before_a_move_counts_no_more() {
    let world = World::new("list-moved");
    let a = one();
    let mut home = world.home();
    let studio = on(&a, "studio");
    home.tell(&format!("known {studio}"));
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", "notes Coming  ;", 10);
    let file = world.dir.join("home").join(homes::FILE);
    let moved = r#"{"version": 1, "rows": {"app/notes#web": {"computer": "c9", "number": 4}}}"#;
    std::fs::write(&file, moved).unwrap();
    let mut node = world.node("a", &a, &world.at());
    node.tell("apps_on -");
    has(&home, "placed", "It moved to another computer since", 40);
    assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), moved);
    // Nor in the next list, which another app makes.
    home.tell(&format!("put diary {studio}"));
    has(&home, "placed", "diary Runs data", 40);
    quiet(3);
    has(&home, "placed", "notes Stuck  It moved", 1);
    let last = node.all(APPS).last().cloned().unwrap();
    assert!(!last.contains("notes"), "{last}");
    assert_eq!(
        std::fs::read_to_string(&file)
            .unwrap()
            .matches("\"c9\"")
            .count(),
        1
    );
    // Chosen again, it is a move that somebody saw.
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", "diary Runs data ;notes Runs data ;", 40);
    lives(&world, &a, 5);
}

/// The first computer says itself what it has: its number when the table is
/// lost or older, and that the app stays there when the record is.
#[test]
fn the_first_computer_says_what_it_has_when_the_home_lost_it() {
    let world = World::new("own-says");
    let at = |name: &str| world.dir.join("home").join(name);
    let six = r#"{"version": 1, "rows": {"app/notes#web": {"computer": "first", "number": 6}}}"#;
    std::fs::create_dir_all(world.dir.join("home")).unwrap();
    std::fs::write(at(homes::FILE), six).unwrap();
    let mut home = first(&world, &[]);
    home.tell("here notes");
    home.wait("own", "notes Runs ;", 30);
    let row = || table(&world.dir.join("home")).table().unwrap().of("notes");
    for back in [None, Some(six.replace('6', "3"))] {
        match back {
            None => std::fs::remove_file(at(homes::FILE)).unwrap(),
            Some(text) => std::fs::write(at(homes::FILE), text).unwrap(),
        }
        quiet(4);
        assert!(row().is_first() && row().number == 6, "{:?}", row());
    }
    home.kill();
    std::fs::remove_file(at("placed.json")).unwrap();
    let mut home = first(&world, &[]);
    home.wait("answers", "yes", 30);
    let a = one();
    let studio = on(&a, "studio");
    home.tell(&format!("known {studio}"));
    home.tell(&format!("put notes {studio}"));
    let mut node = world.node("a", &a, &world.at());
    node.tell("apps_on -");
    has(&home, "placed", "It stays there", 40);
    has(&home, "placed", "notes Stuck  ", 1);
    assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
    assert!(row().is_first() && row().number == 6, "{:?}", row());
}

/// Away for long: one list with all that changed, and what changed twice is
/// done once.
#[test]
fn a_computer_that_was_away_for_long_gets_one_list() {
    let (world, mut home, a, node) = two("list-away");
    let studio = on(&a, "studio");
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
    node.kill();
    for what in [
        "off notes",
        "put diary {}",
        "put clock {}",
        "off clock",
        "put notes {}",
        "off notes",
    ] {
        home.tell(&what.replace("{}", &studio));
    }
    has(&home, "placed", "notes Leaving data", 10);
    let node = world.node("a", &a, &world.at());
    let end = "diary Runs data ;notes Off data ;";
    home.wait("placed", end, 40);
    let apps = node.all(APPS);
    assert!(apps.iter().all(|l| !l.contains("clock")), "{apps:?}");
    let last = apps.last().unwrap();
    assert!(
        last.starts_with("runs daedalus-diary.dbx1,daedalus-diary.webx1 "),
        "{last}"
    );
}

/// A computer of 0.51 has orders, one app at a time, and does the same.
#[test]
fn a_computer_that_knows_no_list_is_told_in_its_own_words() {
    let (world, mut home, a, node) = two("list-before");
    let studio = on(&a, "studio");
    node.kill();
    let mut node = world.process("node", "a", &a, &world.at(), &[("OLDER", "orders")]);
    node.wait("way", "direct", 30);
    home.tell(&format!("version {studio} 0.51.0"));
    home.tell(&format!("put notes {studio}"));
    home.tell(&format!("put diary {studio}"));
    home.wait("placed", "diary Runs data ;notes Runs data ;", 40);
    home.tell("off diary");
    home.wait("placed", "diary Off data ;notes Runs data ;", 30);
    home.tell("delete diary");
    home.wait("placed", RUNS, 30);
    node.wait(APPS, &up("notes", 1).replace("made 1", "made 2"), 5);
    node.tell("lacks memory");
    quiet(1);
    home.tell(&format!("put clock {studio}"));
    has(&home, "placed", "clock Stuck  ", 30);
    // Updated, it has a list: what runs goes on, and nothing starts twice.
    std::fs::write(world.dir.join("a/containers/lacks"), "").unwrap();
    node.kill();
    let mut node = world.node("a", &a, &world.at());
    node.wait("way", "direct", 30);
    has(&node, APPS, "runs daedalus-notes.dbx", 20);
    let before = node.all(APPS).last().cloned().unwrap();
    home.tell(&format!("version {studio} {NEW}"));
    home.tell(&format!("put diary {studio}"));
    has(&home, "placed", "diary Runs data", 30);
    let after = node.all(APPS).last().cloned().unwrap();
    let notes = |l: &str| {
        l.split([',', ' '])
            .filter(|w| w.contains("notes."))
            .map(String::from)
            .collect::<Vec<_>>()
    };
    assert_eq!(notes(&before), notes(&after));
    node.tell("apps_off -");
}

/// Its computer was given up and another one has the app now. When the first
/// one wakes, its copy stops, and what that kept stays there.
#[test]
fn an_old_copy_that_wakes_is_stopped() {
    let case = |name: &str, more: &[(&str, &str)]| {
        let (world, mut home, a, node) = two(name);
        node.kill();
        let node = world.process("node", "a", &a, &world.at(), more);
        node.wait("way", "direct", 30);
        let studio = on(&a, "studio");
        home.tell(&format!("put notes {studio}"));
        home.wait("placed", RUNS, 40);
        runs_there(&node);
        node.kill();
        let b = one();
        let laptop = on(&b, "laptop");
        home.tell(&format!("known {laptop}"));
        has(&home, "placed", "notes Runs data+gone", 10);
        home.tell("forget notes");
        home.wait("placed", "", 5);
        let mut other = world.node("b", &b, &world.at());
        other.tell("apps_on -");
        other.wait("way", "direct", 30);
        home.tell(&format!("version {laptop} {NEW}"));
        home.tell(&format!("put notes {laptop}"));
        home.wait("placed", RUNS, 40);

        home.tell(&format!("known {studio} {laptop}"));
        let node = world.process("node", "a", &a, &world.at(), more);
        node.wait(APPS, &format!("runs  {}", kept("notes")), 40);
        quiet(2);
        node.wait(APPS, &format!("runs  {}", kept("notes")), 1);
        runs_there(&other);
        home.wait("placed", RUNS, 1);
        lives(&world, &b, 3);
    };
    std::thread::scope(|s| {
        s.spawn(|| case("list-woke", &[]));
        // And one that knows no list.
        s.spawn(|| case("list-woke-before", &[("OLDER", "orders")]));
    });
}
