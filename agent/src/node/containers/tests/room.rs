//! Room for an app, and parts that crash (node/checks/).

use super::*;
use crate::node::containers::lead::opens;

/// `app`, which says it needs this much memory.
fn hungry(id: &str, c: char, mb: u32) -> Value {
    let mut a = app(id, c);
    a["runs"]["web"]["limits"] = json!({"memoryMb": mb});
    a
}

/// One app runs, and what this computer has is what `spoil` makes of plenty.
fn one_runs(spoil: impl FnOnce(&mut checks::Here)) -> Fake {
    let f = Fake::new();
    run(&f, &plan(&[("a", app("a", '1'))])).unwrap();
    let mut here = checks::Here::plenty();
    spoil(&mut here);
    f.0.borrow_mut().here = Some(here);
    f.0.borrow_mut().did.clear();
    f
}

pub(super) fn pulled(f: &Fake) -> bool {
    f.0.borrow().did.iter().any(|d| d.starts_with("pull"))
}

const MEMORY: u64 = checks::MB;

#[test]
fn an_app_that_needs_more_than_there_is_is_refused_and_the_others_run_on() {
    let f = one_runs(|h| h.memory_for_apps = Some(500 * MEMORY));
    let before = f.running();
    let mut r = f.runner();
    let two = plan(&[("a", app("a", '1')), ("b", hungry("b", '2', 768))]);
    assert_eq!(
        r.may_add(&two).unwrap_err(),
        "b needs 768 MB of free memory. This computer has 500 MB free. Turn off another app, \
         and try again. Nothing was started."
    );
    // Not one question to podman for it: on a Mac nothing was downloaded.
    assert!(f.0.borrow().did.is_empty());
    assert_eq!(f.running(), before);
    // What it asks for is there: it runs.
    let less = plan(&[("a", app("a", '1')), ("b", hungry("b", '2', 400))]);
    assert_eq!(r.may_add(&less), Ok(()));
    run(&f, &less).unwrap();
    // The same app asking for more is asked for the rest alone.
    let more = |mb| plan(&[("a", app("a", '1')), ("b", hungry("b", '2', mb))]);
    assert_eq!(f.runner().may_add(&more(900)), Ok(()));
    let why = f.runner().may_add(&more(1000)).unwrap_err();
    assert!(why.starts_with("b needs 600 MB of free memory."), "{why}");
}

/// What the home is told, so that it offers only what fits.
#[test]
fn a_computer_says_what_apps_may_still_take() {
    let f = one_runs(|h| h.memory_for_apps = Some(1300 * MEMORY));
    run(&f, &plan(&[("a", hungry("a", '1', 600))])).unwrap();
    let says = |f: &Fake| report(&mut f.runner(), None).memory_free;
    assert_eq!(says(&f), Some(1280 * MEMORY));
    // A Mac has one part of its memory for all of them.
    f.0.borrow_mut().here.as_mut().unwrap().kind = checks::Kind::Mac;
    assert_eq!(says(&f), Some(512 * MEMORY));
    f.0.borrow_mut().here.as_mut().unwrap().memory_for_apps = None;
    assert_eq!(says(&f), None);
}

/// A disk that is full while apps run says so by name, whatever podman says,
/// and the words go with the disk's room.
#[test]
fn a_disk_that_fills_under_what_runs_is_said_and_forgotten() {
    let f = one_runs(|h| h.disk = Some(0));
    let mut r = f.runner();
    let now = report(&mut r, Some("podman ps: no space left on device".into()));
    let why = now.problem.clone().unwrap();
    assert!(
        why.contains("the apps' data") && why.contains("Make room"),
        "{why}"
    );
    // What runs is still seen, and it is looked at again soon.
    assert!(now.apps[0].runs[0].running && !now.well());
    f.0.borrow_mut().here = None;
    assert_eq!(report(&mut r, None).problem, None);
}

/// Memory has one end, of swap too; and a full computer ends an app first.
#[test]
fn an_app_gets_the_memory_it_says_and_no_more() {
    let f = Fake::new();
    let mut a = hungry("a", '1', 64);
    run(&f, &plan(&[("a", a.clone())])).unwrap();
    let has = |arg: &str| f.running()["daedalus-a.web"].1.iter().any(|x| x == arg);
    assert!(has("--memory=64m") && has("--memory-swap=64m"));
    assert!(has("--oom-score-adj=500"));
    // Where only compressed memory swaps, half as much again.
    f.0.borrow_mut().compresses = true;
    run(&f, &plan(&[("a", a.clone())])).unwrap();
    assert!(has("--memory=64m") && has("--memory-swap=96m"));
    // Its own word wins.
    a["runs"]["web"]["limits"]["swapMb"] = json!(80);
    run(&f, &plan(&[("a", a)])).unwrap();
    assert!(has("--memory=64m") && has("--memory-swap=80m"));
}

#[test]
fn an_end_for_want_of_memory_is_said_for_a_day() {
    let f = one_runs(|_| {});
    let web = "daedalus-a.web";
    let mut r = f.runner();
    let stopped = |r: &mut Containers<Fake>| report(r, None).apps[0].stopped.clone();
    assert_eq!(stopped(&mut r), None);
    // Another end is not one of these.
    f.0.borrow_mut().again.insert(web.into(), 1);
    assert_eq!(stopped(&mut r), None);
    let ends = |codes: &[u8], again: u32| {
        f.ran_out(web, codes);
        let mut w = f.0.borrow_mut();
        w.again.insert(web.into(), again);
    };
    ends(&[7, 137], 2);
    let why = "It ran out of memory and was started again.";
    assert_eq!(stopped(&mut r).as_deref(), Some(why));
    // Podman is asked once for each start.
    let asked = || {
        let w = f.0.borrow();
        w.did.iter().filter(|c| c.contains("FinishedAt")).count()
    };
    let before = asked();
    assert_eq!(stopped(&mut r).as_deref(), Some(why));
    assert_eq!(asked(), before);
    f.0.borrow_mut().later = 25 * 60 * 60;
    assert_eq!(stopped(&mut r), None);
    // A later end for another reason, and one that nobody
    // wrote down before the computer started, are not said.
    ends(&[137, 7], 3);
    assert_eq!(stopped(&mut r), None);
    ends(&[], 4);
    assert_eq!(stopped(&mut r), None);
}

#[test]
fn a_part_that_keeps_ending_says_why_only_when_it_is_known() {
    for (codes, why) in [([7, 137], ": it ran out of memory"), ([137, 7], "")] {
        let f = one_runs(|_| {});
        let web = "daedalus-a.web";
        let mut r = f.runner();
        r.keep().unwrap();
        f.ran_out(web, &codes);
        f.0.borrow_mut().again.insert(web.into(), 9);
        r.keep().unwrap();
        let said = format!("Its part \"web\" keeps stopping{why}. It is tried again every minute.");
        assert_eq!(r.waiting["a"], said);
        // The next look, five seconds later: the container is gone by now.
        r.keep().unwrap();
        assert_eq!(r.waiting["a"], said, "at the next look");
    }
}

/// The day is counted from the end itself, also by an agent that came later.
#[test]
fn an_end_keeps_its_day_when_the_agent_starts_again() {
    let f = one_runs(|_| {});
    let web = "daedalus-a.web";
    let day = 24 * 60 * 60;
    f.ran_out(web, &[137]);
    let started = crate::who::now() - day + 60 * 60;
    f.0.borrow_mut().started.insert(web.into(), started);
    // This computer is on for longer than that.
    let on = 10 * day;
    f.0.borrow_mut().later = on;
    let mut r = f.runner();
    assert!(report(&mut r, None).apps[0].stopped.is_some());
    f.0.borrow_mut().later = on + 2 * 60 * 60;
    assert_eq!(report(&mut r, None).apps[0].stopped, None);
}

/// The power went after podman made it and before it started it.
#[test]
fn one_that_never_started_is_started() {
    let f = one_runs(|_| {});
    let web = "daedalus-a.web";
    f.0.borrow_mut().boxes.get_mut(web).unwrap().running = false;
    f.0.borrow_mut().never.insert(web.into());
    // Of the one before it that had this name.
    f.ran_out(web, &[137]);
    let mut r = f.runner();
    assert_eq!(report(&mut r, None).apps[0].stopped, None);
    r.recover().unwrap();
    r.keep().unwrap();
    assert!(f.running().contains_key(web));
}

/// Whoever opens it meanwhile reads the same reason.
#[test]
fn a_visitor_reads_why_it_is_away() {
    let f = Fake::new();
    let mut a = app("a", '1');
    a["route"] = json!({"address": "web", "name": "a.localhost"});
    run(&f, &plan(&[("a", a)])).unwrap();
    let web = "daedalus-a.web";
    let mut r = f.runner();
    let mut not = || {
        let now = report(&mut r, None);
        opens(&r, Some(&now)).remove(0).not
    };
    assert_eq!(not(), None);
    f.0.borrow_mut().boxes.get_mut(web).unwrap().running = false;
    let said = "It stopped. It is being started again.";
    assert_eq!(not().as_deref(), Some(said));
    f.ran_out(web, &[137]);
    f.0.borrow_mut().again.insert(web.into(), 1);
    let said = "It ran out of memory. It is being started again.";
    assert_eq!(not().as_deref(), Some(said));
}

#[test]
fn a_start_that_fails_for_want_of_memory_says_so() {
    let f = Fake::new();
    let web = "daedalus-a.web";
    f.0.borrow_mut().broken.insert(image('d'));
    f.ran_out(web, &[137]);
    let why = run(&f, &plan(&[("a", app("a", 'd'))])).unwrap_err();
    assert!(
        why.contains("apps.a.runs.web stops as soon as it starts: it ran out of memory"),
        "{why}"
    );
}

/// An end is held against the kernel's line of just before it.
#[test]
fn the_kernel_says_which_end_was_for_want_of_memory() {
    let web = "daedalus-a.web";
    let end = crate::who::now() * 1000;
    let said = |ends: &[(u64, u8)], at: u64| {
        let f = one_runs(|_| {});
        f.0.borrow_mut().kernel = killed(at);
        f.0.borrow_mut().codes.insert(web.into(), ends.into());
        f.0.borrow_mut().started.insert(web.into(), end / 1000);
        report(&mut f.runner(), None).apps[0].stopped.is_some()
    };
    assert!(said(&[(end, 137)], end - 40));
    // It was ended by somebody's hand, and before that a part of it by the kernel.
    assert!(!said(&[(end, 137)], end - 60_000));
    // The kernel's line is of the end before this one.
    assert!(!said(&[(end - 2000, 137), (end, 137)], end - 2040));
    assert!(said(&[(end - 2000, 137), (end, 137)], end - 40));
    // It went on, and ended by itself.
    assert!(!said(&[(end, 7)], end - 40));
}

/// Podman still says it runs, and starting it does nothing: it is made anew.
#[test]
fn a_part_whose_process_is_gone_is_seen_and_made_again() {
    let f = one_runs(|_| {});
    let mut r = f.runner();
    r.keep().unwrap();
    assert!(!r.ended());
    let was = f.born("daedalus-a.web");
    f.0.borrow_mut().dead.insert(was);
    assert!(r.ended());
    assert!(!report(&mut r, None).apps[0].runs[0].running);
    r.keep().unwrap();
    assert!(f.born("daedalus-a.web") > was);
    assert!(report(&mut r, None).well() && !r.ended());
}

#[test]
fn a_part_that_keeps_crashing_rests_between_tries_and_is_said() {
    let f = Fake::new();
    let two = plan(&[("a", app("a", '1')), ("b", app("b", '2'))]);
    run(&f, &two).unwrap();
    let web = "daedalus-a.web";
    let podman_did = |times| {
        f.0.borrow_mut().again.insert(web.into(), times);
    };
    // Counted from what it was when the agent came.
    podman_did(100);
    let mut r = f.runner();
    r.keep().unwrap();
    // A few times is not all the time.
    podman_did(104);
    r.keep().unwrap();
    assert!(r.waiting.is_empty() && f.running().len() == 2);
    f.0.borrow_mut().later = 299;
    podman_did(105);
    r.keep().unwrap();
    assert!(r.waiting["a"].contains("keeps stopping"), "{:?}", r.waiting);
    // Gone, or podman would go on starting it.
    let there = || f.0.borrow().boxes.keys().cloned().collect::<Vec<_>>();
    assert_eq!(there(), ["daedalus-b.web"]);
    f.0.borrow_mut().later = 350;
    r.keep().unwrap();
    assert!(!f.running().contains_key(web));
    f.0.borrow_mut().later = 360;
    r.keep().unwrap();
    assert!(r.waiting.is_empty() && f.running().contains_key(web));
    // Once more is enough for the next rest, until it ran for a while.
    podman_did(1);
    r.keep().unwrap();
    assert!(r.waiting.contains_key("a") && there().len() == 1);
    f.0.borrow_mut().later = 1000;
    r.keep().unwrap();
    podman_did(1);
    r.keep().unwrap();
    assert!(r.waiting.is_empty() && f.running().contains_key(web));
    f.0.borrow_mut().later = 2000;
    // One podman does not start itself is counted by the starts here.
    let stop = || f.0.borrow_mut().boxes.get_mut(web).unwrap().running = false;
    for _ in 0..5 {
        stop();
        r.keep().unwrap();
    }
    stop();
    r.keep().unwrap();
    assert!(r.waiting.contains_key("a") && !f.running().contains_key(web));
    // Asked for by a person, it is started at once.
    r.up(&two, true).unwrap();
    assert!(f.running().contains_key(web));
}

/// One that cannot start is said and tried again; the others are up at once.
#[test]
fn an_app_that_cannot_start_keeps_no_other_from_it() {
    let f = Fake::new();
    let two = plan(&[("a", app("a", '1')), ("b", app("b", '2'))]);
    run(&f, &two).unwrap();
    f.0.borrow_mut().boxes.clear();
    // Its image went, and the first pull fails.
    f.0.borrow_mut().images.clear();
    f.0.borrow_mut().fills = Some((u64::MAX, true));
    let why = f.runner().keep().unwrap_err();
    assert!(why.contains("apps.a.runs.web did not start"), "{why}");
    assert_eq!(f.running().keys().collect::<Vec<_>>(), ["daedalus-b.web"]);
    f.runner().keep().unwrap();
    assert_eq!(f.running().len(), 2);
}

#[test]
fn a_computer_with_no_room_left_still_takes_an_app_away() {
    let f = Fake::new();
    let both = plan(&[("a", app("a", '1')), ("b", app("b", '2'))]);
    run(&f, &both).unwrap();
    let mut here = checks::Here::plenty();
    (here.disk, here.memory, here.memory_for_apps) = (Some(0), Some(0), Some(0));
    f.0.borrow_mut().here = Some(here);
    // What runs goes on, and going back and removing are never refused.
    f.runner().keep().unwrap();
    let one = plan(&[("a", app("a", '1'))]);
    assert_eq!(f.runner().may_add(&one), Ok(()));
    run(&f, &one).unwrap();
    assert_eq!(f.running().len(), 1);
    f.runner().go_back("b", false).unwrap();
    assert_eq!(f.running().len(), 2);
}

#[test]
fn images_that_do_not_fit_are_refused_before_a_pull() {
    let f = one_runs(|h| h.disk = Some(6 * checks::GB));
    let two = plan(&[("a", app("a", '1')), ("b", locked("b", '2'))]);
    f.0.borrow_mut().sizes = [(image('2'), Ok(checks::GB))].into();
    assert_eq!(
        run(&f, &two).unwrap_err(),
        "b needs 7 GB of free disk. This computer has 6 GB free. Make room, and try again. \
         Nothing was started."
    );
    // A size nobody can tell is not taken for a small one.
    f.0.borrow_mut().sizes = [(image('2'), Err("it answered 503".into()))].into();
    let why = run(&f, &two).unwrap_err();
    assert!(
        why.contains("could not be downloaded from example.org: it answered 503. Nothing"),
        "{why}"
    );
    assert!(!pulled(&f) && f.0.borrow().minted == 0);
    assert_eq!(f.running().len(), 1);
    // One that is here already is not brought, so nothing is asked of it.
    f.0.borrow_mut().images.insert(image('2'));
    run(&f, &two).unwrap();
}

#[test]
fn a_disk_that_fills_between_the_check_and_the_start_stops_it_whole() {
    let two = plan(&[("a", app("a", '1')), ("b", app("b", '2'))]);
    let whole = |f: &Fake, why: String| {
        assert!(why.starts_with("b needs 2 GB of free disk."), "{why}");
        assert!(why.contains("This computer has 1 GB free."), "{why}");
        assert!(why.ends_with("Nothing was started."), "{why}");
        assert_eq!(f.running().len(), 1);
        assert_eq!(f.0.borrow().disk.next, None);
        // With room again, the same plan runs.
        f.0.borrow_mut().here = None;
        run(f, &two).unwrap();
        assert_eq!(f.running().len(), 2);
    };
    // After it was checked.
    let f = one_runs(|_| ());
    let mut r = f.runner();
    r.check(&two).unwrap();
    f.0.borrow_mut().here.as_mut().unwrap().disk = Some(checks::GB);
    whole(&f, r.apply().unwrap_err());
    // While its image came, which came whole; and one that did not.
    let f = one_runs(|_| ());
    f.0.borrow_mut().fills = Some((checks::GB, false));
    whole(&f, run(&f, &two).unwrap_err());
    let f = one_runs(|_| ());
    f.0.borrow_mut().fills = Some((checks::GB, true));
    let why = run(&f, &two).unwrap_err();
    assert!(
        why.starts_with("b needs 3 GB of free disk. This computer has 1 GB free."),
        "{why}"
    );
    // A pull that failed with room to spare says why itself.
    let f = one_runs(|_| ());
    f.0.borrow_mut().fills = Some((90 * checks::GB, true));
    assert!(run(&f, &two).unwrap_err().contains("was not pulled"));
}

/// A part turned off takes no room, so nothing is asked of a disk that is
/// nearly full: neither for what stays, nor for a copy of what it keeps.
#[test]
fn a_part_is_turned_off_on_a_disk_that_is_nearly_full() {
    let two = |more: bool| {
        let mut a = hungry("a", '1', 300);
        if more {
            a["runs"]["find"] = hungry("a", '2', 900)["runs"]["web"].clone();
        }
        plan(&[("a", a)])
    };
    let f = Fake::new();
    run(&f, &two(true)).unwrap();
    let mut here = checks::Here::plenty();
    here.disk = Some(checks::GB);
    f.0.borrow_mut().here = Some(here);
    assert_eq!(f.running().len(), 2);
    let off = f.runner().may_add(&two(false));
    assert_eq!(off, Ok(()));
    run(&f, &two(false)).unwrap();
    assert_eq!(f.running().len(), 1);
    assert_eq!(super::copies::copies(&f), [""; 0]);
    // On again it is an image to bring, and that has no room.
    let on = f.runner().may_add(&two(true)).unwrap_err();
    assert!(on.contains("free disk"), "{on}");
}
