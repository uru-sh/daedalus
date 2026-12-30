//! An app that says it needs no internet, on the machine of maps.

use super::*;

/// The networks a container joins, in order.
fn joined(f: &Fake, name: &str) -> Vec<String> {
    let w = f.0.borrow();
    let all = w.boxes[name].args.iter();
    all.filter_map(|a| a.strip_prefix("--network=").map(String::from))
        .collect()
}

#[test]
fn an_app_without_the_internet_is_on_a_closed_network() {
    let f = Fake::new();
    let made = |f: &Fake, name: &str| {
        let w = f.0.borrow();
        let made = w
            .did
            .iter()
            .rfind(|c| c.starts_with("network create") && c.ends_with(&format!(" {name}")));
        made.unwrap().clone()
    };
    let rules = |f: &Fake| f.0.borrow().rules.iter().cloned().collect::<Vec<_>>();
    // One that says nothing is as it was before there were two kinds.
    let open = plan(&[("a", app("a", 'a'))]);
    run(&f, &open).unwrap();
    assert_eq!(joined(&f, "daedalus-a.web"), ["daedalus-a"]);
    assert!(made(&f, "daedalus-a").contains(" --opt=isolate=true "));
    let born = f.born("daedalus-a.web");
    assert!(rules(&f).is_empty());

    // Alone, it has no open network at all.
    let mut shut = app("b", 'b');
    shut["runs"]["web"]["withoutInternet"] = json!(true);
    let both = plan(&[("a", app("a", 'a')), ("b", shut.clone())]);
    run(&f, &both).unwrap();
    assert_eq!(joined(&f, "daedalus-b.web"), ["daedalus-b.closed"]);
    assert!(made(&f, "daedalus-b.closed").contains(" --internal "));
    assert!(!f.0.borrow().networks.contains_key("daedalus-b"));
    assert_eq!(
        f.born("daedalus-a.web"),
        born,
        "the other app was left alone"
    );
    let said = "1712:\tfrom all iif lo lookup main".to_string();
    let shuts = |n: u8| format!("1713:\tfrom all to 10.89.{n}.0/24 unreachable");
    assert_eq!(rules(&f), [said.clone(), shuts(1)]);

    // Every container ended and podman started them again: the rules are back
    // at the next look.
    f.0.borrow_mut().rules.clear();
    f.runner().keep().unwrap();
    assert_eq!(rules(&f), [said.clone(), shuts(1)]);

    // A part that needs the internet is on both, and its visits come first.
    let mut two = shut.clone();
    two["runs"]["fetch"] = json!({"image": image('c'), "environment": {}, "mounts": []});
    run(&f, &plan(&[("a", app("a", 'a')), ("b", two)])).unwrap();
    assert_eq!(joined(&f, "daedalus-b.web"), ["daedalus-b.closed"]);
    assert_eq!(
        joined(&f, "daedalus-b.fetch"),
        ["daedalus-b", "daedalus-b.closed"]
    );

    // Its range is another network's after it: that one is not shut.
    run(&f, &plan(&[("a", app("a", 'a')), ("b", app("b", 'b'))])).unwrap();
    assert!(rules(&f).is_empty(), "{:?}", rules(&f));
    assert_eq!(joined(&f, "daedalus-b.web"), ["daedalus-b"]);
}

/// The computer started again, and the program `ip` is gone from it.
#[test]
fn only_the_closed_apps_stop_where_nothing_holds_them_back() {
    let f = Fake::new();
    let mut shut = app("a", 'a');
    shut["runs"]["web"]["withoutInternet"] = json!(true);
    run(&f, &plan(&[("a", shut), ("b", app("b", 'b'))])).unwrap();
    let names = |f: &Fake| f.running().into_keys().collect::<Vec<_>>();
    assert_eq!(names(&f), ["daedalus-a.web", "daedalus-b.web"]);
    // One that podman had started again by itself.
    f.0.borrow_mut().no_ip = true;
    let why = f.runner().keep().unwrap_err();
    assert!(why.contains("cannot be held back here"), "{why}");
    assert_eq!(names(&f), ["daedalus-b.web"]);
    // Nor is it started, and the other one is.
    f.0.borrow_mut().boxes.clear();
    f.runner().keep().unwrap_err();
    assert_eq!(names(&f), ["daedalus-b.web"]);
    f.0.borrow_mut().no_ip = false;
    f.runner().keep().unwrap();
    assert_eq!(names(&f), ["daedalus-a.web", "daedalus-b.web"]);
}

#[test]
fn a_computer_that_cannot_hold_an_app_back_does_not_start_it() {
    let f = Fake::new();
    f.0.borrow_mut().no_ip = true;
    run(&f, &plan(&[("a", app("a", 'a'))])).unwrap();
    let mut shut = app("b", 'b');
    shut["runs"]["web"]["withoutInternet"] = json!(true);
    let why = run(&f, &plan(&[("a", app("a", 'a')), ("b", shut)])).unwrap_err();
    assert!(why.contains("cannot be held back here"), "{why}");
    assert_eq!(
        f.running().into_keys().collect::<Vec<_>>(),
        ["daedalus-a.web"]
    );
}
