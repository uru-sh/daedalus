use super::*;

/// The examples of README.md, in their order: the list, then each case.
fn examples() -> (List, Vec<Thing>) {
    let mut blocks = include_str!("../README.md")
        .split("```json\n")
        .skip(1)
        .map(|b| b.split("```").next().unwrap());
    let list = List::read(blocks.next().unwrap().as_bytes()).unwrap();
    let things: Vec<Thing> = blocks.map(|b| serde_json::from_str(b).unwrap()).collect();
    things.iter().for_each(|t| t.check().unwrap());
    (list, things)
}

fn version(next: Next) -> (&'static str, String) {
    let of = |what, r: &Release| (what, r.version.clone());
    match next {
        Next::Nothing => ("nothing", String::new()),
        Next::To(r) => of("to", r),
        Next::NewerReader(r) => of("newer reader", r),
        Next::NoBuild(r) => of("no build", r),
        Next::TooOld(r) => of("too old", r),
    }
}

fn is(next: Next, what: &'static str, v: &str) {
    assert_eq!(version(next), (what, v.to_string()));
}

#[test]
fn the_examples_say_what_the_page_says() {
    let (list, things) = examples();
    let notes = &list.things["notes"];
    is(notes.next("3.4.0", "linux-arm64", &[]), "to", "3.5.2");
    is(notes.next("3.5.2", "linux-arm64", &[]), "nothing", "");
    is(notes.next("4.0", "linux-arm64", &[]), "nothing", "");
    is(
        notes.next("3.4.0", "linux-riscv64", &[]),
        "no build",
        "3.5.2",
    );
    is(notes.next("2.9.0", "linux-x64", &[]), "too old", "3.5.2");

    let [same, stop, needs, mac, _tool] = &things[..] else {
        panic!("{} examples", things.len());
    };
    assert_eq!(same.now.data, Data::Same);

    is(stop.next("2.9.0", "linux-x64", &[]), "to", "3.0.4");
    is(stop.next("3.0.4", "linux-x64", &[]), "to", "3.5.2");
    is(stop.first("linux-x64", &[]), "to", "3.5.2");

    is(needs.next("17.2", "linux-x64", &[]), "to", "17.7");
    is(needs.next("17.7", "linux-x64", &[]), "newer reader", "18.1");
    is(needs.next("17.7", "linux-x64", &["convert"]), "to", "18.1");
    is(needs.first("linux-x64", &[]), "to", "17.7");

    let both = ["linux-2", "linux-3"];
    is(mac.first("mac-arm64", &both), "to", "4");
    is(mac.first("mac-arm64", &both[..1]), "to", "3");
    is(mac.first("mac-arm64", &both[1..]), "newer reader", "4");
    is(mac.first("mac-x64", &both), "no build", "4");
}

#[test]
fn what_is_not_said_is_the_careful_answer() {
    let data = |text: &str| {
        let r: Release = serde_json::from_str(text).unwrap();
        r.data
    };
    assert_eq!(data(r#"{"version":"1","builds":{}}"#), Data::OneWay);
    let new_word = r#"{"version":"1","builds":{},"data":"two-ways","colour":"red"}"#;
    assert_eq!(data(new_word), Data::OneWay);
}

#[test]
fn a_list_that_is_wrong_is_not_read() {
    let (list, _) = examples();
    let good = serde_json::to_string(&list).unwrap();
    assert_eq!(List::read(good.as_bytes()).unwrap(), list);
    for (from, to) in [
        ("\"format\":1", "\"format\":2"),
        ("2026-12-28T10:00:00Z", "2026-12-28"),
        ("2027-03-28", "28 March"),
        ("\"3.5.2\"", "\"v3.5.2\""),
        ("\"3.0.0\"", "\"../3\""),
        ("sha256:1111", "sha256:111"),
        ("sha256:1111", "sha512:1111"),
        (":146000000", ":0"),
    ] {
        assert!(good.contains(from), "{from}");
        assert!(
            List::read(good.replace(from, to).as_bytes()).is_err(),
            "{to}"
        );
    }
}

#[test]
fn a_list_speaks_for_its_last_day_too() {
    let (list, _) = examples();
    assert!(!list.old("2027-03-28T23:59:59Z"));
    assert!(list.old("2027-03-29T00:00:00Z"));
}

fn linux(version: &str, talk: &str, data: &str) -> Release {
    let digest = format!("sha256:{}", version.repeat(64));
    let text = format!(
        r#"{{"version":"{version}","needs":["{talk}"],"data":"{data}",
            "builds":{{"mac-arm64":{{"digest":"{digest}","size":9}}}}}}"#
    );
    serde_json::from_str(&text).unwrap()
}

/// The Linux of the Mac moves with nobody pressing.
#[test]
fn what_moves_by_itself_never_goes_back() {
    let takes = |lists: &[&Release], runs: Option<&Release>| {
        let things: Vec<_> = lists
            .iter()
            .map(|now| Thing {
                now: (*now).clone(),
                before: vec![],
            })
            .collect();
        by_itself(&things, runs, "mac-arm64", &["linux-2"]).map(|r| r.version.clone())
    };
    let [three, four] = ["3", "4"].map(|v| linux(v, "linux-2", "same"));
    let other = linux("5", "linux-3", "same");
    assert_eq!(takes(&[&four], Some(&three)).as_deref(), Some("4"));
    // A later list has an older one, or none this agent can work with.
    assert_eq!(takes(&[&three], Some(&four)), None);
    assert_eq!(takes(&[&other], Some(&four)), None);
    assert_eq!(takes(&[], Some(&four)), None);
    // Then the list the agent was built with is looked in.
    assert_eq!(takes(&[&other, &four], Some(&three)).as_deref(), Some("4"));
    assert_eq!(takes(&[&other, &three], None).as_deref(), Some("3"));
    // Nobody is there to say yes to one that shuts the way back.
    let shuts = linux("4", "linux-2", "one-way");
    assert_eq!(takes(&[&shuts], Some(&three)), None);
    assert_eq!(takes(&[&shuts], None).as_deref(), Some("4"));
    // An agent that went back cannot work with the one its later self brought.
    assert_eq!(takes(&[&three], Some(&other)).as_deref(), Some("3"));
    let mut far = four.clone();
    far.comes_from = Some("3.5".into());
    assert_eq!(takes(&[&far], Some(&three)), None);
}
