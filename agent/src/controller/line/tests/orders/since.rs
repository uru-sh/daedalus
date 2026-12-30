//! What changed between a choice and the moment its computer hears it, and
//! records that are older than what the computers have.

use super::*;

fn file(world: &World, name: &str) -> std::path::PathBuf {
    world.dir.join("home").join(name)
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

/// The home's record comes back from the days when a choice still waited.
#[test]
fn a_choice_is_nothing_once_the_app_moved() {
    let world = World::new("since-moved");
    let (a, b) = (one(), one());
    let (studio, laptop) = (on(&a, "studio"), on(&b, "laptop"));
    let mut home = world.home();
    home.tell(&format!("known {studio} {laptop}"));
    home.tell(&format!("put notes {studio}"));
    home.wait("placed", "notes Waiting  ;", 10);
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
    has(&home, "placed", "moved after this was chosen", 30);
    has(&home, "placed", "notes Refused  ", 1);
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
        node.kill();
        home.tell(&format!("says {laptop}"));
        let _ = std::fs::remove_file(file(&world, "first"));
        home.tell(&format!("put notes {studio}"));
        home.wait("placed", "notes Waiting  ;", 10);
        if !first.is_empty() {
            std::fs::write(file(&world, "first"), first).unwrap();
        }
        home.tell(&format!("says {laptop}{says}"));
        node = wakes(&world, "a", &a);
        has(&home, "placed", why, 30);
        has(&home, "placed", "notes Refused  ", 1);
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
    has(&home, "placed", "notes Waiting  nobody can say", 30);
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
    // It sleeps and says nothing; then it is back, and has it.
    there.kill();
    home.kill();
    std::fs::write(file(&world, "placed.json"), then).unwrap();
    let mut home = world.home();
    std::thread::sleep(Duration::from_secs(5));
    lives(&world, &b, 3);
    let mut there = wakes(&world, "b", &b);
    std::thread::sleep(Duration::from_secs(5));
    lives(&world, &b, 3);
    // An order for the app says nothing either, for it may have been heard.
    home.tell("comes_home notes");
    assert_ne!(home.answer("comes_home", 0, 5), "done");
    // Once it is gone there, the record is right.
    there.tell("takes_off notes");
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
    let older = older.replace('7', "3");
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
    has(&home, "placed", "notes Waiting data", 1);
    home.tell("comes_home notes");
    let why = home.answer("comes_home", 0, 5);
    assert!(why.contains("is on studio"), "{why}");
    lives(&world, &a, 2);
}
