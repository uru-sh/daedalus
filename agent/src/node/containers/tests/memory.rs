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
         that: it did not answer. What ran before runs again."
    );
    holds_only(&f, &small(), "refused");
    assert_eq!(starts(&f), ["linux 3012"]);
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
    let away = "Your other apps here are away for a moment when it goes.";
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

/// A home from before this had apps in all of a quarter.
#[test]
fn apps_that_ran_with_less_run_on_and_the_page_says_why() {
    let f = mac();
    f.0.borrow_mut().memory = None;
    let full = plan(&[("a", needs("a", 'a', 2048))]);
    run(&f, &full).unwrap();
    {
        let mut w = f.0.borrow_mut();
        w.memory = Some(AppsMemory::of(8 * GB));
        w.too_much = Some(2049);
    }
    let mut r = f.runner();
    r.keep().unwrap();
    r.keep().unwrap();
    assert_eq!(starts(&f), ["linux 2560"]);
    holds_only(&f, &full, "in the size there is");
    let notes = report(&mut r, None).notes;
    assert!(notes
        .iter()
        .any(|n| n.starts_with("The apps here need 2.5 GB")));
    // Another start of Daedalus tries it again.
    f.0.borrow_mut().too_much = None;
    let mut r = f.runner();
    r.keep().unwrap();
    assert_eq!(starts(&f), ["linux 2560"]);
    assert_eq!(r.short, None);
    holds_only(&f, &full, "in its own size");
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
    });
}
