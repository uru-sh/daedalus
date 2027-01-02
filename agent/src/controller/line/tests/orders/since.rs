//! What changed between a choice and the moment its computer hears it, and
//! records that are older than what the computers have.

use super::*;

fn file(world: &World, name: &str) -> std::path::PathBuf {
    world.dir.join("home").join(name)
}

/// As root writes it on NixOS: it takes the seconds in the file `slow`.
pub fn slowly(w: homes::Write<'_>) -> Result<(), String> {
    let slow = std::fs::read_to_string(w.path.with_file_name("slow"));
    if let Some(secs) = slow.ok().and_then(|s| s.parse().ok()) {
        std::thread::sleep(Duration::from_secs(secs));
    }
    homes::plainly(w)
}

/// `notes` was chosen for studio, and its row is being written.
fn while_it_is_written(world: &World, home: &mut Side, studio: &str) {
    std::fs::write(file(world, "slow"), "4").unwrap();
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", "notes Coming  ;", 10);
    std::thread::sleep(Duration::from_secs(2));
}

fn row(world: &World) -> homes::Row {
    let table = table(&world.dir.join("home")).table().unwrap();
    table.of("notes")
}

/// Up, with apps on.
fn wakes(world: &World, dir: &str, id: &Identity) -> Side {
    let mut node = world.node(dir, id, &world.at());
    node.tell("apps_on -");
    node.wait("way", "direct", 30);
    node
}

/// The only computer goes, and the home knows it: before that, the table can
/// still be written for it. The computer has its line a moment before the home
/// says so.
fn sleeps(home: &Side, node: Side) {
    home.wait("lines", "1", 30);
    node.kill();
    home.wait("lines", "0", 30);
}

/// The home's record comes back from the days when a choice still waited.
#[test]
fn a_choice_is_nothing_once_the_app_moved() {
    let world = World::new("since-moved");
    let (a, b) = (one(), one());
    let (studio, laptop) = (on(&a, "studio"), on(&b, "laptop"));
    let mut home = world.home();
    home.tell(&format!("known {studio} {laptop}"));
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", "notes Coming  ;", 10);
    let then = std::fs::read(file(&world, "placed.json")).unwrap();
    home.tell("off notes");
    home.wait("placed", "", 5);
    home.tell(&format!("put notes {laptop}"));
    let there = wakes(&world, "b", &b);
    home.wait("placed", RUNS, 40);
    lives(&world, &b, 2);
    // The other one sleeps, so nobody says that the app is there.
    there.kill();
    home.kill();
    std::fs::write(file(&world, "placed.json"), then).unwrap();
    let home = world.home();
    let node = wakes(&world, "a", &a);
    has(&home, "placed", "It moved to another computer since", 30);
    has(&home, "placed", "notes Stuck  ", 1);
    assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
    lives(&world, &b, 2);
}

/// The computer it was chosen for slept for weeks.
#[test]
fn a_choice_waits_and_what_it_asked_is_asked_again() {
    let world = World::new("since-weeks");
    let (a, b) = (one(), one());
    let (studio, laptop) = (on(&a, "studio"), on(&b, "laptop"));
    let mut home = world.home();
    home.tell(&format!("known {studio} {laptop}"));
    let mut node = wakes(&world, "a", &a);
    for (first, says, why) in [
        // Turned on at the first computer, by hand.
        ("notes is on server", "", "notes is on server"),
        // Put on another computer, at that computer.
        ("", " notes", "runs on laptop already"),
    ] {
        sleeps(&home, node);
        home.tell(&format!("says {laptop}"));
        let _ = std::fs::remove_file(file(&world, "first"));
        home.tell(&format!("put notes {studio}"));
        home.wait("placed", "notes Coming  ;", 10);
        if !first.is_empty() {
            std::fs::write(file(&world, "first"), first).unwrap();
        }
        home.tell(&format!("says {laptop}{says}"));
        node = wakes(&world, "a", &a);
        has(&home, "placed", why, 30);
        has(&home, "placed", "notes Stuck  ", 1);
        assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
        assert_eq!(row(&world), homes::Row::default());
    }
    // Nor is it turned on at the first computer now.
    home.tell("comes_home notes");
    let why = home.answer("comes_home", 0, 5);
    assert!(why.contains("runs on laptop already"), "{why}");

    // While nobody can say, it waits, and the page says for what.
    home.tell(&format!("says {laptop}"));
    std::fs::write(file(&world, "first"), "?").unwrap();
    home.tell(&format!("put notes {studio}"));
    has(&home, "placed", "notes Coming  nobody can say", 30);
    assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
    std::fs::remove_file(file(&world, "first")).unwrap();
    home.wait("placed", RUNS, 70);
    lives(&world, &a, 2);
}

/// The home's record comes back from when the app was somewhere else.
#[test]
fn an_older_record_takes_no_app_from_the_computer_that_has_it() {
    let (world, mut home, a, _node) = two("since-record");
    let b = one();
    let (studio, laptop) = (on(&a, "studio"), on(&b, "laptop"));
    home.tell(&format!("known {studio} {laptop}"));
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
    let then = std::fs::read(file(&world, "placed.json")).unwrap();
    home.tell("delete notes");
    home.wait("placed", "", 30);
    home.tell(&format!("put notes {laptop}"));
    let there = wakes(&world, "b", &b);
    home.wait("placed", RUNS, 40);
    lives(&world, &b, 3);
    // It sleeps and says nothing; then it says that it has it.
    there.kill();
    home.kill();
    std::fs::write(file(&world, "placed.json"), then).unwrap();
    let mut home = world.home();
    std::thread::sleep(Duration::from_secs(1));
    lives(&world, &b, 3);
    home.tell(&format!("says {laptop} notes"));
    std::thread::sleep(Duration::from_secs(8));
    lives(&world, &b, 3);
    home.tell("comes_home notes");
    assert_ne!(home.answer("comes_home", 0, 5), "done");
    // Once it is gone there, the record is right.
    home.tell(&format!("says {laptop}"));
    let started = Instant::now();
    while row(&world).number == 3 {
        assert!(started.elapsed() < Duration::from_secs(70), "not repaired");
        std::thread::sleep(Duration::from_millis(100));
    }
    lives(&world, &a, 4);
}

/// The table is lost, or comes back older, after an app moved often.
#[test]
fn a_lost_table_goes_on_from_the_number_the_computer_has() {
    let (world, mut home, a, node) = two("since-table");
    let studio = on(&a, "studio");
    let six = r#"{"version": 1, "rows": {"app/notes#web": {"computer": "first", "number": 6}}}"#;
    std::fs::write(file(&world, homes::FILE), six).unwrap();
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
    lives(&world, &a, 7);
    let older = std::fs::read_to_string(file(&world, homes::FILE)).unwrap();
    // The number alone: the computer's own id may have a 7 too.
    let mut older: serde_json::Value = serde_json::from_str(&older).unwrap();
    older["rows"]["app/notes#web"]["number"] = json!(3);
    let older = older.to_string();
    // It says so with the next word on how it is.
    std::thread::sleep(Duration::from_secs(4));
    for back in [None, Some(older)] {
        match back {
            None => std::fs::remove_file(file(&world, homes::FILE)).unwrap(),
            Some(text) => std::fs::write(file(&world, homes::FILE), text).unwrap(),
        }
        std::thread::sleep(Duration::from_secs(4));
        lives(&world, &a, 7);
        // So the next version is taken.
        home.tell(&format!("put notes {studio}"));
        std::thread::sleep(Duration::from_secs(3));
        home.wait("placed", RUNS, 30);
        assert_eq!(number_there(&world, "a"), 7);
        assert!(node.is(APPS, &up("notes", 1)), "{:?}", node.all(APPS));
    }
}

/// A torn record there says nothing of what is there.
#[test]
fn a_computer_that_cannot_read_its_orders_keeps_its_data_in_the_record() {
    let (world, mut home, a, node) = two("since-torn");
    let studio = on(&a, "studio");
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", RUNS, 30);
    home.tell("off notes");
    home.wait("placed", OFF, 30);
    node.kill();
    let orders = world.dir.join("a/containers/orders.json");
    std::fs::write(&orders, "{").unwrap();
    let node = world.node("a", &a, &world.at());
    node.wait("way", "direct", 30);
    home.tell(&format!("put notes {studio}"));
    has(&home, "placed", "Nothing was changed: its record", 30);
    has(&home, "placed", "notes Coming data", 1);
    home.tell("comes_home notes");
    let why = home.answer("comes_home", 0, 5);
    assert!(why.contains("is on studio"), "{why}");
    lives(&world, &a, 2);
}

/// A person takes the choice back in the seconds the table takes, and turns the
/// app on at the first computer.
#[test]
fn a_choice_taken_back_while_its_row_is_written_starts_nothing() {
    let (world, mut home, a, node) = two("since-back");
    let studio = on(&a, "studio");
    while_it_is_written(&world, &mut home, &studio);
    home.tell("off notes");
    assert_eq!(home.answer("off", 0, 5), "done");
    home.tell("comes_home notes");
    assert_eq!(home.answer("comes_home", 0, 20), "done");
    std::fs::remove_file(file(&world, "slow")).unwrap();
    // Nor does the next list.
    home.tell(&format!("put diary {studio} plain"));
    home.wait("placed", "diary Runs data ;", 40);
    let apps = node.all(APPS);
    assert!(apps.iter().all(|l| !l.contains("notes")), "{apps:?}");
    assert_eq!(row(&world).computer, homes::FIRST);
}

/// Or chooses another computer.
#[test]
fn a_choice_changed_while_its_row_is_written_starts_nothing() {
    let (world, mut home, a, node) = two("since-other");
    let (studio, laptop) = (on(&a, "studio"), on(&one(), "laptop"));
    home.tell(&format!("known {studio} {laptop}"));
    while_it_is_written(&world, &mut home, &studio);
    home.tell(&format!("put notes {laptop}"));
    assert_eq!(home.answer("put", 1, 5), "done");
    std::thread::sleep(Duration::from_secs(8));
    assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
}

/// Two apps in one list: the second is taken back while the row of the first is
/// written, so its own is never written.
#[test]
fn a_choice_taken_back_before_its_row_is_written_moves_nothing() {
    let (world, mut home, a, node) = two("since-second");
    let studio = on(&a, "studio");
    sleeps(&home, node);
    std::fs::write(file(&world, "slow"), "4").unwrap();
    home.tell(&format!("put diary {studio} plain"));
    home.tell(&format!("put notes {studio}"));
    has(&home, "placed", "notes Coming", 10);
    let node = wakes(&world, "a", &a);
    std::thread::sleep(Duration::from_secs(2));
    home.tell("off notes");
    assert_eq!(home.answer("off", 0, 5), "done");
    home.wait("placed", "diary Runs data ;", 40);
    assert_eq!(row(&world), homes::Row::default());
    let apps = node.all(APPS);
    assert!(apps.iter().all(|l| !l.contains("notes")), "{apps:?}");
}

/// The app came home as number 4, and the table comes back from before that.
/// The app runs on, and with the no that was said to it.
#[test]
fn an_older_table_stops_no_app_of_the_first_computer() {
    let world = World::new("since-own");
    let table = |computer: &str, number: u32| {
        let row = json!({"computer": computer, "number": number});
        let table = json!({"version": 1, "rows": {"app/notes#web": row}});
        std::fs::create_dir_all(world.dir.join("home")).unwrap();
        std::fs::write(file(&world, homes::FILE), table.to_string()).unwrap();
    };
    table(homes::FIRST, 4);
    let mut home = lists::first(&world, &[]);
    home.tell("here notes no");
    home.wait("own", "notes Runs no;", 30);
    home.kill();
    table("c9", 3);
    let home = lists::first(&world, &[]);
    let started = Instant::now();
    while row(&world).computer != homes::FIRST {
        assert!(started.elapsed() < Duration::from_secs(30), "not repaired");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(row(&world).number, 4);
    std::thread::sleep(Duration::from_secs(5));
    has(&home, APPS, "runs daedalus-notes.db", 1);
    home.wait("own", "notes Runs no;", 1);
    let apps = home.all(APPS);
    assert!(apps.iter().all(|l| !l.contains(answers::MORE)), "{apps:?}");
}

/// It did not start on studio, so it was turned on at the first computer. Studio
/// loses its record, and hears of another app.
#[test]
fn what_did_not_start_there_never_does_once_it_lives_elsewhere() {
    let (world, mut home, a, mut node) = two("since-stuck");
    let studio = on(&a, "studio");
    node.tell("lacks memory");
    std::thread::sleep(Duration::from_secs(1));
    home.tell(&format!("put notes {studio} plain"));
    has(&home, "placed", "notes Stuck", 30);
    home.tell("comes_home notes");
    assert_eq!(home.answer("comes_home", 0, 5), "done");
    home.wait("placed", "", 5);
    node.kill();
    std::fs::write(world.dir.join("a/containers/lacks"), "").unwrap();
    std::fs::remove_file(world.dir.join("a/containers/orders.json")).unwrap();
    let node = wakes(&world, "a", &a);
    home.tell(&format!("put diary {studio} plain"));
    home.wait("placed", "diary Runs data ;", 40);
    let apps = node.all(APPS);
    assert!(apps.iter().all(|l| !l.contains("notes")), "{apps:?}");
    assert_eq!(row(&world).computer, homes::FIRST);
}

/// `notes` runs on studio, which leaves the home asleep and is given up.
fn given_up(name: &str) -> (World, Side, Identity) {
    let (world, mut home, a, node) = two(name);
    home.tell(&format!("put notes {} plain", on(&a, "studio")));
    home.wait("placed", RUNS, 40);
    node.kill();
    home.tell("known ");
    has(&home, "placed", "notes Runs data+gone", 10);
    home.tell("forget notes");
    home.wait("placed", "", 5);
    (world, home, a)
}

/// Another computer has it now, and the home's record is lost: the table and
/// the number studio has still say which copy is the old one.
#[test]
fn an_old_copy_stops_also_when_the_record_is_lost() {
    let (world, mut home, a) = given_up("since-woke");
    let b = one();
    let (studio, laptop) = (on(&a, "studio"), on(&b, "laptop"));
    home.tell(&format!("known {laptop}"));
    let other = wakes(&world, "b", &b);
    home.tell(&format!("version {laptop} {NEW}"));
    home.tell(&format!("put notes {laptop} plain"));
    home.wait("placed", RUNS, 40);
    home.kill();
    std::fs::remove_file(file(&world, "placed.json")).unwrap();
    let mut home = world.home();
    home.tell(&format!("known {studio} {laptop}"));
    let node = wakes(&world, "a", &a);
    has(&node, APPS, "runs  folders /d/", 40);
    std::thread::sleep(Duration::from_secs(5));
    has(&node, APPS, "runs  folders /d/", 1);
    has(&other, APPS, "runs daedalus-notes.db", 1);
    lives(&world, &b, 3);
}

/// Given up, then chosen for the same computer again: it runs there. It goes on
/// when the record comes back from between the two: that it is gone counts from
/// the list that said so first, which is older than the choice.
#[test]
fn an_app_chosen_again_for_the_computer_it_was_given_up_on_runs() {
    let (world, mut home, a) = given_up("since-again");
    let studio = on(&a, "studio");
    let then = std::fs::read(file(&world, "placed.json")).unwrap();
    home.tell(&format!("known {studio}"));
    home.tell(&format!("put notes {studio} plain"));
    has(&home, "placed", "notes Coming", 10);
    let node = wakes(&world, "a", &a);
    home.wait("placed", RUNS, 40);
    std::thread::sleep(Duration::from_secs(3));
    home.wait("placed", RUNS, 1);
    has(&node, APPS, "runs daedalus-notes.db", 1);

    home.kill();
    std::fs::write(file(&world, "placed.json"), then).unwrap();
    let mut home = world.home();
    home.tell(&format!("put diary {studio} plain"));
    has(&home, "placed", "diary Runs data ;", 60);
    std::thread::sleep(Duration::from_secs(3));
    has(&node, APPS, "daedalus-notes.webx1", 1);
}
