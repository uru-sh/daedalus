//! What a person said yes or no to goes with the app: it comes and stays so,
//! whatever happens between the choice and the start.

use super::*;
use crate::controller::placed::Folder;
use crate::controller::questions::Answers;
use daedalus_plan::{document::Plan, rows};

/// What the folders of the first computer say: each app has one that is right,
/// but those with `gone` in their name, until the file `back` is there.
pub fn folder(_: &Places, app: &str, said: &Answers) -> Folder {
    let dir = std::env::var(format!("{ROLE}_DIR")).unwrap();
    match app.starts_with("gone") && !Path::new(&dir).join("back").exists() {
        true => Folder::Gone,
        false => Folder::Right(Box::new(with(own(app, "home"), said))),
    }
}

/// `plan` with these answers. `more` is what its app asks: a yes brings one
/// part more, and its memory.
pub fn with(mut plan: Plan, said: &Answers) -> Plan {
    if said.get("more") == Some(&true) {
        for (id, app) in &mut plan.apps {
            let mut more = app.runs["db"].clone();
            more.mounts.clear();
            app.runs.insert("more".into(), more);
            let lives = plan.homes[&rows::app(id, "db")];
            plan.homes.insert(rows::app(id, "more"), lives);
        }
    }
    plan
}

/// What is said among the words of a test: `yes` or `no`.
pub fn answers(words: &[&str]) -> Answers {
    let said = |word: &str| words.contains(&word);
    let any = said("yes") || said("no");
    let more = any.then(|| ("more".into(), said("yes")));
    more.into_iter().collect()
}

pub fn say_home(placed: &Places, registry: &Registry) {
    let rows = placed.all(registry).unwrap();
    let all = rows.iter().map(|p| {
        let why = p.why.as_ref().map(|w| w.says.as_str());
        let why = why.or(p.next.as_deref());
        let why = why.unwrap_or_default();
        let flags = [
            (p.data, "data"),
            (p.gone, "gone"),
            (p.sent, "sent"),
            (p.held, "held"),
            flag(&p.answers),
        ];
        let flags = flags.iter().filter(|(is, _)| *is).map(|(_, f)| *f);
        let flags = flags.collect::<Vec<_>>().join("+");
        format!("{} {:?} {flags} {why};", p.app, p.is)
    });
    say("placed", &all.collect::<String>());
    let here = placed.owns().unwrap_or_default().into_iter();
    let here = here.map(|(app, (is, why, said))| {
        let why = why.map_or(String::new(), |w| w.says);
        let (said, flag) = flag(&said);
        format!("{app} {is:?} {}{why};", if said { flag } else { "" })
    });
    say("own", &here.collect::<String>());
    // What the page of the own home reads (home/apps.rs, `own`).
    let page = placed.said_here().unwrap_or_default().into_iter();
    let page = page.map(|(app, said)| format!("{app} {};", flag(&said).1));
    say("page", &page.collect::<String>());
    let ended = rows.iter().filter(|p| p.ended.is_some());
    say(
        "ended",
        &ended.map(|p| format!("{};", p.app)).collect::<String>(),
    );
}

/// The same, as the test reads it.
pub fn flag(said: &Answers) -> (bool, &'static str) {
    let yes = said.get("more");
    (yes.is_some(), if yes == Some(&true) { "yes" } else { "no" })
}

pub const MORE: &str = "daedalus-notes.morex1";

/// Refused, it runs on as before, and the page says the answer it runs with:
/// else there is nothing to change, and what is said is not so.
#[test]
fn a_change_that_is_refused_leaves_the_answer_of_before() {
    let (world, mut home, a, mut node) = two("answers-refused");
    let studio = on(&a, "studio");
    let mark = || {
        let kept = std::fs::read_to_string(world.dir.join("home/placed.json")).unwrap();
        let (_, mark) = kept.split_once(r#""mark":""#).unwrap();
        mark[..16].to_string()
    };
    home.tell(&format!("put notes {studio} no"));
    home.wait("placed", "notes Runs data+no ;", 30);
    let was = mark();
    node.tell("lacks memory");
    std::thread::sleep(Duration::from_millis(100));
    home.tell(&format!("put notes {studio} yes"));
    has(&home, "placed", "of free memory", 30);
    has(&home, "placed", "notes Runs data+no ", 1);
    assert!(node.is(APPS, &up("notes", 1)), "{:?}", node.all(APPS));
    // So it is on the disk, for a home that starts anew. What it runs is no
    // other either, so the page still offers the newer version.
    assert_eq!(mark(), was);
    home.kill();
    let mut home = world.home();
    has(&home, "placed", "notes Runs data+no ", 30);
    node.tell("lacks nothing");
    std::thread::sleep(Duration::from_millis(100));
    home.tell(&format!("put notes {studio} yes"));
    home.wait("placed", "notes Runs data+yes ;", 30);
    assert_ne!(mark(), was);
    has(&node, APPS, MORE, 5);

    // One that never ran keeps what was said, for the next try.
    node.tell("lacks memory");
    std::thread::sleep(Duration::from_millis(100));
    home.tell(&format!("put clock {studio} no"));
    has(&home, "placed", "clock Stuck no ", 30);
}

/// The app lives at the first computer and is chosen for another one that is
/// away. Where it is cannot be seen for a while, and the home starts anew.
#[test]
fn an_app_moves_home_waits_and_starts_with_the_answer_it_was_chosen_with() {
    for (said, more) in [("yes", true), ("no", false)] {
        let world = World::new(&format!("answers-moves-{said}"));
        let a = one();
        let studio = on(&a, "studio");
        let mut home = world.home();
        home.tell(&format!("known {studio}"));
        home.tell(&format!("put notes {studio} {said}"));
        home.wait("placed", &format!("notes Coming {said} ;"), 10);
        std::fs::write(world.dir.join("home/first"), "?").unwrap();
        let mut node = world.node("a", &a, &world.at());
        node.tell("apps_on -");
        node.wait("way", "direct", 30);
        let waits = format!("notes Coming {said} nobody can say");
        has(&home, "placed", &waits, 30);
        assert!(node.is(APPS, NOTHING), "{:?}", node.all(APPS));
        home.kill();
        let home = world.home();
        has(&home, "placed", &waits, 40);
        std::fs::remove_file(world.dir.join("home/first")).unwrap();
        home.wait("placed", &format!("notes Runs data+{said} ;"), 70);
        lives(&world, &a, 2);
        has(&node, APPS, "daedalus-notes.webx1", 5);
        let all = node.all(APPS);
        assert_eq!(all.last().unwrap().contains(MORE), more, "{all:?}");
    }
}

/// A folder that comes back brings its app back, with what was said to it.
#[test]
fn a_no_stays_when_a_folder_comes_back() {
    let world = World::new("answers-folder");
    let back = world.dir.join("home/back");
    std::fs::create_dir_all(back.parent().unwrap()).unwrap();
    std::fs::write(&back, "").unwrap();
    let mut home = lists::first(&world, &[]);
    home.tell("here gone-notes yes");
    home.wait("own", "gone-notes Runs yes;", 30);
    home.tell("here gone-clock no");
    home.wait("own", "gone-clock Runs no;gone-notes Runs yes;", 30);
    home.kill();
    std::fs::remove_file(&back).unwrap();
    let home = lists::first(&world, &[]);
    has(&home, APPS, "runs  folders ", 30);
    home.kill();
    std::fs::write(&back, "").unwrap();
    let home = lists::first(&world, &[]);
    has(&home, APPS, "daedalus-gone-notes.morex", 30);
    has(&home, APPS, "daedalus-gone-clock.webx", 10);
    home.wait("own", "gone-clock Runs no;gone-notes Runs yes;", 30);
    let all = home.all(APPS);
    assert!(!all.last().unwrap().contains("gone-clock.more"), "{all:?}");
}

/// Off with its data, it is offered with what was said to it, not anew.
#[test]
fn a_no_is_still_said_of_an_app_that_was_taken_off_with_its_data() {
    let world = World::new("answers-off-here");
    let mut home = lists::first(&world, &[]);
    home.tell("here notes no");
    home.wait("own", "notes Runs no;", 30);
    home.wait("page", "notes no;", 5);
    home.tell("left_here notes");
    home.wait("own", "", 10);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(home.all("page").last().unwrap(), "notes no;");
}

/// A change was refused, and later its computer lost its record of the list:
/// what was refused does not start with the next list.
#[test]
fn what_was_refused_does_not_start_by_itself_later() {
    let (world, mut home, a, mut node) = two("answers-refused-later");
    let studio = on(&a, "studio");
    home.tell(&format!("put notes {studio} no"));
    home.wait("placed", "notes Runs data+no ;", 30);
    home.wait("ended", "notes;", 5);
    node.tell("lacks memory");
    std::thread::sleep(Duration::from_millis(100));
    home.tell(&format!("put notes {studio} yes"));
    has(&home, "placed", "of free memory", 30);
    node.tell("lacks nothing");
    std::thread::sleep(Duration::from_millis(100));
    node.kill();
    std::fs::remove_file(world.dir.join("a/containers/orders.json")).unwrap();
    let mut node = world.node("a", &a, &world.at());
    node.tell("apps_on -");
    node.wait("way", "direct", 30);
    home.tell(&format!("put clock {studio} plain"));
    has(&home, "placed", "clock Runs", 60);
    std::thread::sleep(Duration::from_secs(2));
    has(&home, "placed", "notes Runs data+no", 1);
    let all = node.all(APPS);
    assert!(!all.last().unwrap().contains(MORE), "{all:?}");
}
