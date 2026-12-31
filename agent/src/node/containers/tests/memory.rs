//! A Mac's small Linux follows what its apps need (memory.rs).

use super::*;
use crate::node::checks::GB;

fn needs(id: &str, c: char, mb: u32) -> Value {
    let mut a = app(id, c);
    a["runs"]["web"]["limits"] = json!({"memoryMb": mb});
    a
}

/// A Mac of 8 GB: 2 GB to 4 GB.
fn mac() -> Fake {
    let f = Fake::new();
    let mut here = checks::Here::plenty();
    here.kind = checks::Kind::Mac;
    here.arch = Some(checks::Arch::Arm64);
    here.system = checks::read::mac_system("ProductVersion: 26.1\n");
    here.virtualization = Some(true);
    let memory = AppsMemory::of(8 * GB);
    here.memory_for_apps = Some(memory.for_apps() * checks::MB);
    {
        let mut w = f.0.borrow_mut();
        w.memory = Some(memory);
        w.here = Some(here);
    }
    f
}

/// Each start of the Linux with another size, since the last question.
fn starts(f: &Fake) -> Vec<String> {
    let did = std::mem::take(&mut f.0.borrow_mut().did);
    did.into_iter().filter(|d| d.starts_with("linux")).collect()
}

fn small() -> Plan {
    plan(&[("a", needs("a", 'a', 500))])
}

fn both() -> Plan {
    plan(&[("a", needs("a", 'a', 500)), ("b", needs("b", 'b', 2000))])
}

fn both_run() -> Fake {
    let f = mac();
    run(&f, &small()).unwrap();
    run(&f, &both()).unwrap();
    f.0.borrow_mut().did.clear();
    f
}

#[test]
fn it_grows_once_for_an_app_and_the_others_come_back() {
    let f = mac();
    run(&f, &small()).unwrap();
    assert!(starts(&f).is_empty(), "they fit in the least");
    let born = f.born("daedalus-a.web");
    run(&f, &both()).unwrap();
    let did = f.0.borrow().did.clone();
    let at = |what: &str| did.iter().position(|d| d.starts_with(what)).unwrap();
    assert!(at("pull") < at("linux"), "nobody is away for a download");
    assert_eq!(starts(&f), ["linux 3012"]);
    holds_only(&f, &both(), "grown");
    assert!(f.born("daedalus-a.web") > born);
    // Looked at again, and one more that fits: nobody is away.
    let born = f.born("daedalus-a.web");
    f.runner().keep().unwrap();
    let mut three = both();
    let c = plan(&[("c", app("c", 'c'))]);
    three.apps.extend(c.apps);
    three.homes.extend(c.homes);
    run(&f, &three).unwrap();
    assert!(starts(&f).is_empty());
    assert_eq!(f.born("daedalus-a.web"), born);
    let said = report(&mut f.runner(), None);
    // The home counts with what each of them has.
    let each = said.apps.iter().map(|a| (a.memory, a.runs[0].memory));
    let has = [(500, Some(500)), (2000, Some(2000)), (0, None)];
    assert_eq!(each.collect::<Vec<_>>(), has);
    assert_eq!(said.memory.map(|m| (m.now, m.apps)), Some((3012, 2500)));
}

#[test]
fn a_size_that_does_not_start_leaves_the_others_as_they_were() {
    let f = mac();
    run(&f, &small()).unwrap();
    f.0.borrow_mut().too_much = Some(3000);
    let mut r = f.runner();
    r.check(&both()).unwrap();
    assert_eq!(
        r.apply().unwrap_err(),
        "The apps here need 3 GB of memory together, and this Mac could not start them with \
         that: it did not answer. Restart this Mac, and try again. What ran before runs again."
    );
    holds_only(&f, &small(), "refused");
    assert_eq!(starts(&f), ["linux 3012"]);
    // Asked again it is refused before anything is downloaded or copied.
    let why = r.may_add(&both()).unwrap_err();
    assert!(
        why.ends_with("Restart this Mac, and try again. Nothing was started."),
        "{why}"
    );
    assert_eq!(r.may_add(&small()), Ok(()));
    assert!(f.0.borrow().did.is_empty());
    // The home asks again and again: the same words, and nobody is away.
    let born = f.born("daedalus-a.web");
    r.check(&both()).unwrap();
    assert!(r.apply().unwrap_err().contains("it did not answer"));
    assert!(starts(&f).is_empty());
    assert_eq!(f.born("daedalus-a.web"), born);
}

/// One that does not start is tried again by the home: the others are away
/// for the first try alone.
#[test]
fn an_app_that_does_not_start_takes_the_others_away_once() {
    let f = mac();
    run(&f, &small()).unwrap();
    f.0.borrow_mut().broken.insert(image('b'));
    run(&f, &both()).unwrap_err();
    holds_only(&f, &small(), "back");
    assert_eq!(starts(&f), ["linux 3012"]);
    run(&f, &both()).unwrap_err();
    assert!(starts(&f).is_empty());
}

#[test]
fn it_gets_smaller_when_an_app_leaves_and_says_so_before() {
    let away = "Your other apps here are away for a minute or more when it goes.";
    let f = both_run();
    assert!(f.runner().goes("b").unwrap().ends_with(away));
    f.runner().remove_app("b", false).unwrap();
    assert_eq!(starts(&f), ["linux 2048"]);
    holds_only(&f, &small(), "removed");
    // The last one: nobody is left to be away.
    assert!(!f.runner().goes("a").unwrap().contains(away));
    f.runner().remove_app("a", false).unwrap();
    assert!(starts(&f).is_empty());

    // The home takes it off.
    let f = both_run();
    let off = goes::order(plan(&[]), &["b"], &[]);
    f.runner().carry(&off).unwrap();
    assert_eq!(starts(&f), ["linux 2048"]);
    holds_only(&f, &small(), "taken off");

    // It does not start with less: the app is gone all the same.
    let f = both_run();
    f.0.borrow_mut().too_much = Some(0);
    f.runner().carry(&off).unwrap();
    holds_only(&f, &small(), "with what there was");
    assert_eq!(f.0.borrow().memory.as_ref().unwrap().now, 3012);
}

/// A home from before sizes followed the apps, where `extra` ran beside one
/// that asks for all of a quarter. The Mac cannot start more.
fn from_before(extra: &[(&str, Value)]) -> (Fake, Plan) {
    let f = mac();
    f.0.borrow_mut().memory = None;
    let mut apps = vec![("a", needs("a", 'a', 2048))];
    apps.extend(extra.iter().cloned());
    let full = plan(&apps);
    run(&f, &full).unwrap();
    let mut w = f.0.borrow_mut();
    w.memory = Some(AppsMemory::of(8 * GB));
    w.too_much = Some(2049);
    w.did.clear();
    drop(w);
    (f, full)
}

const SHORT: &str = "The apps here ask for 2 GB of memory together and have 1.5 GB.";

/// Nobody was asked, so nobody is away: not at the first look after the
/// update, and not at the next start of Daedalus.
#[test]
fn a_look_never_changes_the_size_and_the_page_says_what_is_short() {
    let (f, full) = from_before(&[]);
    let mut r = f.runner();
    r.recover().unwrap();
    r.keep().unwrap();
    f.runner().keep().unwrap();
    assert!(starts(&f).is_empty());
    holds_only(&f, &full, "in the size there is");
    let short = |r: &mut Containers<Fake>| report(r, None).notes.contains(&SHORT.to_string());
    assert!(short(&mut r));
    // The next change that asks for more gives them all what they ask for.
    f.0.borrow_mut().too_much = None;
    let more = plan(&[("a", needs("a", 'a', 2100)), ("b", app("b", 'b'))]);
    r.check(&more).unwrap();
    r.apply().unwrap();
    assert_eq!(starts(&f), ["linux 2612"]);
    assert!(!short(&mut r), "the note goes when it is over");
}

/// Its apps have less than they ask for, and more does not start: only what
/// asks for more is refused, and it takes the others away once.
#[test]
fn where_more_does_not_start_only_what_asks_for_more_is_refused() {
    let (f, full) = from_before(&[("c", needs("c", 'c', 100))]);
    let mut r = f.runner();
    let mut more = full.clone();
    let b = plan(&[("b", needs("b", 'b', 300))]);
    more.apps.extend(b.apps);
    more.homes.extend(b.homes);
    for starts_now in [vec!["linux 2960"], vec![]] {
        let did = r.check(&more).and_then(|_| r.apply());
        assert!(did.unwrap_err().contains("What ran before runs again."));
        assert_eq!(starts(&f), starts_now);
        holds_only(&f, &full, "one more was refused");
    }
    // Another version that asks for no more.
    let newer = plan(&[("a", needs("a", 'e', 2048)), ("c", needs("c", 'c', 100))]);
    r.check(&newer).unwrap();
    r.apply().unwrap();
    holds_only(&f, &newer, "updated");
    // And one goes: what is left still asks for more than there is.
    let off = goes::order(plan(&[]), &["c"], &[]);
    r.carry(&off).unwrap();
    holds_only(&f, &plan(&[("a", needs("a", 'e', 2048))]), "taken off");
    assert!(starts(&f).is_empty());
}

/// The one that stays does not answer, and that keeps no other here.
#[test]
fn an_app_leaves_beside_one_that_does_not_answer() {
    let f = both_run();
    f.0.borrow_mut().mute.insert(image('a'));
    let mut r = f.runner();
    let off = goes::order(plan(&[]), &["b"], &[]);
    r.carry(&off).unwrap();
    assert_eq!(starts(&f), ["linux 2048"]);
    holds_only(&f, &small(), "b is gone");
    r.carry(&off).unwrap();
    assert!(starts(&f).is_empty(), "once");
}

/// "It is gone" is said when the others are back.
#[test]
fn the_others_are_waited_for_when_one_left() {
    let f = both_run();
    {
        let mut w = f.0.borrow_mut();
        w.dazed.insert(image('a'));
        w.data.wakes = Some(Duration::from_secs(30));
    }
    let mut r = f.runner();
    r.remove_app("b", false).unwrap();
    assert!(f.0.borrow().mute.is_empty(), "it answers again");
    assert_eq!(r.not_back(), None);
}

/// `p`, as a person puts it, and how often the Linux started again for it.
fn put(r: &mut Containers<Fake>, f: &Fake, p: &Plan) -> (Result<(), String>, Vec<String>) {
    let did = r.may_add(p).and_then(|()| r.check(p));
    let did = did.and_then(|_| r.apply());
    (did, starts(f))
}

/// A person asks for b, and a does not answer anyway: b comes, and what goes
/// wrong is said of b.
#[test]
fn one_that_did_not_answer_before_holds_up_no_other() {
    let f = mac();
    run(&f, &small()).unwrap();
    f.0.borrow_mut().mute.insert(image('a'));
    f.0.borrow_mut().did.clear();
    let mut r = f.runner();
    assert_eq!(
        put(&mut r, &f, &both()),
        (Ok(()), vec!["linux 3012".into()])
    );
    holds_only(&f, &both(), "b is there");
    assert_eq!(r.not_back(), None, "it was not there before either");
    // An update that asks for more.
    let more = |c| plan(&[("a", needs("a", 'a', 500)), ("b", needs("b", c, 2200))]);
    assert_eq!(put(&mut r, &f, &more('e')).0, Ok(()));
    holds_only(&f, &more('e'), "b is newer");

    f.0.borrow_mut().broken.insert(image('f'));
    let worse = plan(&[("a", needs("a", 'a', 500)), ("b", needs("b", 'f', 2400))]);
    let why = put(&mut r, &f, &worse).0.unwrap_err();
    assert!(
        why.starts_with("apps.b.") && why.contains("What ran before runs again"),
        "{why}"
    );
    holds_only(&f, &more('e'), "back");
}

/// Its database does not answer, so its other part waits. That is not b's.
#[test]
fn a_part_that_waits_beside_it_holds_up_no_other() {
    let f = mac();
    let of = |more: &[(&str, Value)]| {
        let mut all = vec![("a", parts('1', '2', '3'))];
        all.extend(more.iter().cloned());
        plan(&all)
    };
    run(&f, &of(&[])).unwrap();
    f.0.borrow_mut().mute.insert(image('2'));
    f.0.borrow_mut().did.clear();
    let two = of(&[("b", needs("b", 'b', 2000))]);
    let mut r = f.runner();
    assert_eq!(put(&mut r, &f, &two), (Ok(()), vec!["linux 2512".into()]));
    assert!(f.running().contains_key("daedalus-b.web"));
    assert!(r.waiting["a"].starts_with("Not all of it runs yet"));
    f.0.borrow_mut().mute.clear();
    r.keep().unwrap();
    holds_only(&f, &two, "the next look");
}

/// One that answered before has to come back. The new one stays all the same.
#[test]
fn one_that_answered_before_and_does_not_after_it_is_named() {
    let not = "a answered before and does not yet. This Mac looks again every minute.";
    let begin = || {
        let f = mac();
        run(&f, &small()).unwrap();
        f.0.borrow_mut().dazed.insert(image('a'));
        f.0.borrow_mut().did.clear();
        f
    };
    let f = begin();
    let mut r = f.runner();
    assert_eq!(
        put(&mut r, &f, &both()),
        (Ok(()), vec!["linux 3012".into()])
    );
    holds_only(&f, &both(), "b stays");
    assert_eq!(r.not_back().as_deref(), Some(not));
    assert_eq!(r.not_back(), None, "said once");
    // It only takes longer.
    let f = begin();
    f.0.borrow_mut().data.wakes = Some(Duration::from_secs(60));
    let mut r = f.runner();
    assert_eq!(put(&mut r, &f, &both()).0, Ok(()));
    assert_eq!(r.not_back(), None);
    // b does not start, and a is not back after that.
    let f = begin();
    f.0.borrow_mut().broken.insert(image('b'));
    let why = put(&mut f.runner(), &f, &both()).0.unwrap_err();
    assert!(
        why.starts_with("apps.b.") && why.ends_with(&format!("is not all back. {not}")),
        "{why}"
    );
}

/// Less is asked for: a part that is turned off, or a newer version.
#[test]
fn it_gets_smaller_when_an_app_asks_for_less_and_once() {
    let less = plan(&[("a", needs("a", 'a', 500)), ("b", needs("b", 'b', 300))]);
    let f = both_run();
    let mut r = f.runner();
    assert_eq!(put(&mut r, &f, &less), (Ok(()), vec!["linux 2048".into()]));
    holds_only(&f, &less, "with less");
    assert_eq!(put(&mut r, &f, &less), (Ok(()), vec![]), "asked again");
    // It does not start with less. Nobody is away for that twice.
    let f = both_run();
    f.0.borrow_mut().too_much = Some(0);
    let mut r = f.runner();
    assert_eq!(put(&mut r, &f, &less), (Ok(()), vec!["linux 2048".into()]));
    assert_eq!(put(&mut r, &f, &less), (Ok(()), vec![]));
}

/// An answer given anew: the part it turns on or off is what changes. A no asks
/// for no room, also where the apps here have more than there is.
#[test]
fn another_answer_goes_the_way_of_more_and_of_less() {
    let with = |find: bool| {
        let mut its = needs("b", 'b', 500);
        if find {
            its["runs"]["find"] = needs("b", 'd', 2000)["runs"]["web"].clone();
        }
        plan(&[("a", needs("a", 'a', 500)), ("b", its)])
    };
    let (yes, no) = (with(true), with(false));
    let f = mac();
    let mut r = f.runner();
    assert_eq!(put(&mut r, &f, &no), (Ok(()), vec![]));
    assert_eq!(r.may_add(&yes), Ok(()));
    assert_eq!(put(&mut r, &f, &yes), (Ok(()), vec!["linux 3512".into()]));
    holds_only(&f, &yes, "with it");
    let room = f.0.borrow().here.as_ref().unwrap().memory_for_apps;
    f.0.borrow_mut().here.as_mut().unwrap().memory_for_apps = Some(2000 * checks::MB);
    assert_eq!(r.may_add(&no), Ok(()));
    assert_eq!(put(&mut r, &f, &no), (Ok(()), vec!["linux 2048".into()]));
    holds_only(&f, &no, "without it");
    assert!(r.may_add(&yes).is_err(), "and a yes does ask");
    f.0.borrow_mut().here.as_mut().unwrap().memory_for_apps = room;
    // It does not start with more: it runs on without, in what it had.
    f.0.borrow_mut().too_much = Some(3000);
    assert!(put(&mut r, &f, &yes).0.is_err());
    holds_only(&f, &no, "a yes that was refused");
}

/// The Linux starts again for one app: why another one stopped is still said,
/// until that one itself is changed.
#[test]
fn why_an_app_stopped_is_said_after_another_size() {
    let f = mac();
    let mut r = f.runner();
    put(&mut r, &f, &small()).0.unwrap();
    let web = "daedalus-a.web";
    f.ran_out(web, &[137]);
    f.0.borrow_mut().again.insert(web.into(), 1);
    let said = |r: &mut Containers<Fake>| report(r, None).apps[0].stopped.is_some();
    assert!(said(&mut r));
    // The log of the kernel that ended it goes with that start.
    f.0.borrow_mut().kernel.clear();
    assert_eq!(
        put(&mut r, &f, &both()),
        (Ok(()), vec!["linux 3012".into()])
    );
    assert!(said(&mut r));
    let mut more = both();
    more.apps.extend(plan(&[("a", needs("a", 'a', 600))]).apps);
    put(&mut r, &f, &more).0.unwrap();
    assert!(!said(&mut r), "it has more now");
}

/// The power went after the change was kept: the same order makes it smaller,
/// and no look does.
#[test]
fn a_cut_before_it_got_smaller_is_made_good_by_the_same_order() {
    let off = goes::order(plan(&[]), &["b"], &[]);
    let late = std::cell::Cell::new(0);
    cut_everywhere(&both_run, &|f| f.runner().carry(&off).unwrap(), &|f, at| {
        f.0.borrow_mut().did.clear();
        let mut r = f.runner();
        r.recover().unwrap();
        r.keep().unwrap();
        assert!(starts(f).is_empty(), "{at}: a look");
        let gone = f.0.borrow().disk.current.as_ref().unwrap().apps.len() == 1;
        r.carry(&off).unwrap();
        let times = starts(f);
        late.set(late.get() + usize::from(gone && !times.is_empty()));
        assert_eq!(f.0.borrow().memory.as_ref().unwrap().now, 2048, "{at}");
        holds_only(f, &small(), at);
        r.carry(&off).unwrap();
        f.runner().carry(&off).unwrap();
        assert!(starts(f).is_empty(), "{at}: once");
    });
    assert!(late.get() > 3, "it was cut in between");
}

#[test]
fn an_app_that_was_taken_off_comes_back_as_any_other() {
    let away = || {
        let f = both_run();
        f.runner().remove_app("b", false).unwrap();
        f.0.borrow_mut().did.clear();
        f
    };
    let f = away();
    f.runner().go_back("b", false).unwrap();
    assert_eq!(starts(&f), ["linux 3012"]);
    holds_only(&f, &both(), "b is back");
    // It does not start with that.
    let f = away();
    f.0.borrow_mut().too_much = Some(3000);
    let mut r = f.runner();
    let why = r.go_back("b", false).unwrap_err();
    assert!(
        why.starts_with("b stays off. The apps here need 3 GB"),
        "{why}"
    );
    assert!(why.ends_with("What ran before runs again."), "{why}");
    holds_only(&f, &small(), "b stays off");
    assert_eq!(starts(&f), ["linux 3012"]);
    let why = r.go_back("b", false).unwrap_err();
    assert!(why.ends_with("Nothing was started."), "{why}");
    assert!(starts(&f).is_empty(), "and nobody is away again");
}

/// Two orders in turn take everybody away once for each smaller size.
#[test]
fn what_needs_more_than_a_size_that_did_not_start_is_not_tried() {
    let f = mac();
    run(&f, &small()).unwrap();
    f.0.borrow_mut().too_much = Some(3000);
    let other = plan(&[("a", needs("a", 'a', 500)), ("c", needs("c", 'c', 2200))]);
    let mut r = f.runner();
    let mut away = Vec::new();
    for p in [other.clone(), both(), other.clone(), both(), other.clone()] {
        let (did, times) = put(&mut r, &f, &p);
        away.extend(times);
        let why = did.unwrap_err();
        assert!(why.contains("Restart this Mac, and try again"), "{why}");
    }
    assert_eq!(away, ["linux 3212", "linux 3012"]);
    // One that starts says nothing of the larger ones.
    let fits = plan(&[("a", needs("a", 'a', 500)), ("c", needs("c", 'c', 1800))]);
    assert_eq!(put(&mut r, &f, &fits), (Ok(()), vec!["linux 2812".into()]));
    let (did, times) = put(&mut r, &f, &other);
    assert!(did.is_err() && times.is_empty(), "{times:?}");
    let why = r.may_add(&other).unwrap_err();
    assert!(
        why.contains(
            "need 3.2 GB of memory together, and this Mac could not start them with 3 GB: "
        ),
        "{why}"
    );
}

/// What the apps here were given is taken already.
#[test]
fn an_app_that_does_not_fit_beside_those_here_is_refused() {
    let f = both_run();
    let with = |mb| {
        let mut all = both();
        all.apps.extend(plan(&[("c", needs("c", 'c', mb))]).apps);
        all.homes.insert("c".into(), 1);
        all
    };
    let why = f.runner().may_add(&with(1100)).unwrap_err();
    assert!(
        why.contains("3.5 GB for all its apps, and 2.5 GB of it is taken"),
        "{why}"
    );
    assert_eq!(f.runner().may_add(&with(1000)), Ok(()));
}

#[test]
fn before_another_size_each_app_ends_before_its_database() {
    let f = mac();
    let of = |more: &[(&str, Value)]| {
        let mut all = vec![("a", parts('1', '2', '3')), ("c", needs("c", 'c', 100))];
        all.extend(more.iter().cloned());
        plan(&all)
    };
    run(&f, &of(&[])).unwrap();
    f.0.borrow_mut().did.clear();
    run(&f, &of(&[("b", needs("b", 'b', 2000))])).unwrap();
    let did = f.0.borrow().did.clone();
    let of = |d: &&String| d.starts_with("stop") || d.starts_with("linux");
    let did: Vec<_> = did.iter().filter(of).map(String::as_str).collect();
    assert_eq!(
        did,
        [
            "stop --ignore daedalus-a.a daedalus-c.web",
            "stop --ignore daedalus-a.database",
            "stop --ignore daedalus-a.cache",
            "linux 2612",
        ]
    );
}

#[test]
fn a_power_cut_around_another_size_leaves_a_whole_plan() {
    let one = || {
        let f = mac();
        run(&f, &small()).unwrap();
        f
    };
    cut_everywhere(&one, &|f| run(f, &both()).unwrap(), &|f, at| {
        let current = f.0.borrow().disk.current.clone().unwrap();
        holds_only(f, &current, at);
        run(f, &both()).unwrap();
        holds_only(f, &both(), at);
        assert_eq!(f.0.borrow().memory.as_ref().unwrap().now, 3012, "{at}");
    });
    let remove = |f: &Fake| drop(f.runner().remove_app("b", true).unwrap());
    cut_everywhere(&both_run, &remove, &|f, at| {
        let current = f.0.borrow().disk.current.clone().unwrap();
        assert!([small().apps, both().apps].contains(&current.apps), "{at}");
        holds_only(f, &current, at);
        let size = if current.apps.len() == 1 { 2048 } else { 3012 };
        assert_eq!(f.0.borrow().memory.as_ref().unwrap().now, size, "{at}");
    });
}
