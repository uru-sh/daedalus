//! What is said about the line: whose note is believed, and what of one from
//! before the update still holds.

use daedalus_core::meeting::address;
use daedalus_core::meeting::signed::Bytes32;

use super::*;

fn note(id: &Identity, number: u64, address: &str) -> String {
    Address::sign(id, number, vec![at(address)]).unwrap()
}
fn at(address: &str) -> address::Way {
    address::Way {
        kind: KIND.into(),
        address: address.into(),
        relays: vec![],
        direct: vec!["127.0.0.1:9".into()],
    }
}

#[test]
fn a_note_that_is_old_altered_or_somebody_elses_changes_nothing() {
    let (home, other) = (one(), one());
    let key = home.public_key().to_bytes();
    let dir = std::env::temp_dir().join(format!("daedalus-line-notes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = daedalus_core::net::home::NodeLine::default();
    line.open(
        Arc::new(Files(dir.join(crate::line::FILE))),
        one(),
        Who::Computer,
    );
    let kept = || {
        let home = Kept::load(&Files(dir.join(crate::line::FILE))).home;
        home.map(|home| (home.key.0, home.address))
    };
    let told = |note: &str| {
        line.told(
            &key,
            Told {
                address: Some(note.into()),
                ..Default::default()
            },
        )
    };
    let addresses: Vec<_> = (0..3).map(|_| one().public_key_hex()).collect();
    let (first, second) = (note(&home, 5, &addresses[0]), note(&home, 6, &addresses[1]));
    told(&first);
    assert_eq!(kept(), Some((key, first.clone())));
    told(&second);
    let good = Some((key, second.clone()));
    assert_eq!(kept(), good);
    // Said again by whoever kept the old one.
    told(&first);
    assert_eq!(kept(), good);
    // One character of it changed, anywhere.
    let newer = note(&home, 7, &addresses[2]);
    for at in 0..newer.len() {
        let mut altered = newer.clone().into_bytes();
        altered[at] ^= 1;
        if let Ok(altered) = String::from_utf8(altered) {
            told(&altered);
            assert_eq!(kept(), good, "{at}");
        }
    }
    // Signed by another key.
    told(&note(&other, 8, &addresses[2]));
    assert_eq!(kept(), good);
    told(&newer);
    assert_eq!(kept(), Some((key, newer)));
    // The home has a line no more.
    line.told(&key, Told::default());
    assert_eq!(kept(), None);
    line.close();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A file of agent 0.50 is read, and one written now is still a file to it.
#[test]
fn a_home_that_was_known_before_the_update_is_still_known() {
    let (home, me) = (one(), one());
    let key = home.public_key().to_bytes();
    let dir = std::env::temp_dir().join(format!("daedalus-line-known-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(crate::line::FILE);
    let address = one().public_key_hex();
    let old = |number| daedalus_core::meeting::before::sign(&home, number, &at(&address)).unwrap();
    let kept = serde_json::json!({
        "address_key": Bytes32(*me.seed()),
        "on": false,
        "home": {"key": Bytes32(key), "note": old(5), "relay": "https://one.example", "pass": "p"},
    });
    std::fs::write(&file, kept.to_string()).unwrap();
    let line = daedalus_core::net::home::NodeLine::default();
    line.open(
        Arc::new(Files(dir.join(crate::line::FILE))),
        me,
        Who::Computer,
    );
    assert!(line.knows(&digest(&key)));
    let known = Kept::load(&Files(file.clone())).home.unwrap();
    assert_eq!(known.address, old(5));
    let one = |url: &str, pass: &str| Relay {
        url: url.into(),
        pass: Some(pass.into()),
    };
    assert_eq!(known.relays, [one("https://one.example", "p")]);

    let relays = vec![
        one("https://one.example", "q"),
        one("https://two.example", "r"),
    ];
    let told = Told {
        address: Some(note(&home, 7, &address)),
        before: Before::new(old(6), &relays),
        relays: relays.clone(),
    };
    line.told(&key, told);
    let text: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let says = &text["home"];
    assert_eq!(
        (&says["note"], &says["relay"], &says["pass"]),
        (&old(6).into(), &"https://one.example".into(), &"q".into())
    );
    assert_eq!(
        Kept::load(&Files(file.clone())).home.unwrap().relays,
        relays
    );
    line.close();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a home of a later version may say of its relays, heard and kept. And
/// where what is kept of the home cannot be read at all, the computer's own
/// address stays: its passes are for that one.
#[test]
fn a_relay_of_another_shape_costs_neither_the_answer_nor_the_address() {
    let (home, me) = (one(), one());
    let key = home.public_key().to_bytes();
    let dir = std::env::temp_dir().join(format!("daedalus-line-shape-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(crate::line::FILE);
    let relays = serde_json::json!([
        {"url": "https://two.example", "pass": {"kind": "token/1"}},
        {"kind": "relay/2"},
        "https://three.example",
        {"url": "https://one.example", "pass": "p"},
    ]);
    let good = [Relay {
        url: "https://one.example".into(),
        pass: Some("p".into()),
    }];
    let address = note(&home, 1, &one().public_key_hex());
    let told = serde_json::json!({"address": address, "relays": relays});
    let told: Told = serde_json::from_value(told).unwrap();
    assert_eq!(told.address.as_ref(), Some(&address));
    assert_eq!(told.relays, good);

    let load = |home: serde_json::Value| {
        let kept =
            serde_json::json!({"address_key": Bytes32(*me.seed()), "on": true, "home": home});
        std::fs::write(&file, kept.to_string()).unwrap();
        let kept = Kept::load(&Files(file.clone()));
        assert_eq!((kept.address_key.0, kept.on), (*me.seed(), true));
        kept.home
    };
    let known = serde_json::json!({"key": Bytes32(key), "address": address, "relays": relays});
    let known = load(known).unwrap();
    assert_eq!((known.address, known.relays), (address, good.to_vec()));
    for unread in [
        serde_json::json!({"key": 7}),
        "home".into(),
        serde_json::Value::Null,
    ] {
        assert!(load(unread).is_none());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The home gives a pass for the address its computer signed, and for no
/// other; it keeps the newest one.
#[test]
fn the_home_believes_only_its_computers_own_note() {
    let world = World::new("told");
    let (id, other) = (one(), one());
    let key = id.public_key().to_bytes();
    let registry = Arc::new(Registry::new(Arc::default(), Limits::default()));
    let second = "https://second.example";
    let open = HomeLine::open(Place {
        keys: Arc::new(Keys::fixed(&world.home).unwrap()),
        registry: Arc::downgrade(&registry),
        relays: vec![Server::at(&world.url), Server::at(second)],
        dir: world.dir.clone(),
        port: Some(0),
        visits: Arc::new(Visits::new(
            &world.dir,
            crate::controller::visits::moved(vec![]),
        )),
    });
    let open = open.unwrap();
    until("on", 10, || open.0.tell(&key, &Ask::default()).is_ok());
    let ask = |note: &str| {
        let ask = Ask {
            address: Some(note.to_string()),
            ..Ask::default()
        };
        open.0.tell(&key, &ask)
    };
    let heard = || {
        open.0
            .note(&key)
            .unwrap()
            .way(KIND)
            .unwrap()
            .address
            .clone()
    };
    let addresses: Vec<_> = (0..2).map(|_| one().public_key_hex()).collect();
    let (old, new) = (note(&id, 1, &addresses[0]), note(&id, 2, &addresses[1]));
    let told = ask(&new).unwrap();
    let theirs = Address::open(
        told.address.as_ref().unwrap(),
        &world.home.public_key().to_bytes(),
    );
    let theirs = theirs.unwrap();
    assert_eq!(theirs.way(KIND).unwrap().relays.len(), 2);
    // A pass for each relay, and for that one alone.
    let urls: Vec<_> = told.relays.iter().map(|r| r.url.as_str()).collect();
    assert_eq!(urls, [world.url.as_str(), second]);
    for (relay, server) in told.relays.iter().zip(&open.0.place.relays) {
        let pass = relay.pass.as_ref().unwrap();
        for other in &open.0.place.relays {
            let good = Pass::open(pass, &other.name, unix()).is_ok();
            assert_eq!(good, other.name == server.name);
        }
    }
    ask(&old).unwrap();
    assert_eq!(heard(), addresses[1]);
    // Another's, one of a newer kind, one too long: the home says all the same
    // how it is called, gives no pass, and still knows the note of before.
    let newer = serde_json::json!({"v": 3, "key": Bytes32(key), "number": 9});
    let newer = daedalus_core::meeting::signed::sign(&id, b"address/3", b"", &newer).unwrap();
    for unread in [note(&other, 3, &addresses[0]), newer, "x".repeat(99_999)] {
        let told = ask(&unread).unwrap();
        assert!(told.address.is_some() && told.relays.len() == 2);
        assert!(told.relays.iter().all(|r| r.pass.is_none()));
        assert_eq!(heard(), addresses[1]);
    }
    // Before the computer has a line it asks without a note: no pass yet.
    let told = open.0.tell(&key, &Ask::default()).unwrap();
    assert!(told.address.is_some() && told.relays.iter().all(|r| r.pass.is_none()));

    // One of 0.50 hears the same in its own words, and says its own.
    let old = daedalus_core::meeting::before::sign(&id, 4, &at(&addresses[0])).unwrap();
    let told = open.0.tell(
        &key,
        &serde_json::from_value(serde_json::json!({"note": old})).unwrap(),
    );
    let told = serde_json::to_value(told.unwrap()).unwrap();
    assert_eq!(heard(), addresses[0]);
    assert_eq!(told["relay"], world.url);
    assert_eq!(told["pass"], told["relays"][0]["pass"]);
    let theirs = |field: &str| {
        let home = world.home.public_key().to_bytes();
        Address::open(told[field].as_str().unwrap(), &home).unwrap()
    };
    let (new, old) = (theirs("address"), theirs("note"));
    assert_eq!(old.way(KIND).unwrap().relays.len(), 1);
    assert!(old.number < new.number);
}

/// A line starts without its relays and gets them a moment later. In between,
/// nobody hears an address: a computer would keep it in the place of a good one,
/// and find the home by its own network alone.
#[test]
fn an_address_is_said_only_with_its_relays() {
    let world = World::new("whole");
    let home = |relays: Vec<Server>| {
        Arc::new(HomeLine {
            place: Place {
                keys: Arc::new(Keys::fixed(&world.home).unwrap()),
                registry: Weak::new(),
                relays,
                dir: world.dir.clone(),
                port: Some(0),
                visits: Arc::new(Visits::new(
                    &world.dir,
                    crate::controller::visits::moved(vec![]),
                )),
            },
            now: Mutex::default(),
            stop: Shutdown::new(),
        })
    };
    let kept = Kept::load(&Files(world.dir.join("none")));
    let key = one().public_key().to_bytes();
    let relays = |home: &HomeLine| {
        let told = home.tell(&key, &Ask::default()).ok()?;
        let of = world.home.public_key().to_bytes();
        let address = Address::open(&told.address.unwrap(), &of).unwrap();
        Some(address.way(KIND).unwrap().relays.len())
    };
    let two = home(vec![
        Server::at(&world.url),
        Server::at("https://two.example"),
    ]);
    two.start(&kept, world.home.clone()).unwrap();
    assert_eq!(relays(&two), None);
    two.keep_up(&kept).unwrap();
    assert_eq!(relays(&two), Some(2));
    two.off();
    // One that has no relay says the address it has.
    let none = home(vec![]);
    none.start(&kept, world.home.clone()).unwrap();
    assert_eq!(relays(&none), Some(0));
    none.off();
}

/// Up for longer than a pass runs: a relay that turns an end away for its old
/// one lets it in with the new one, the home's and a computer's alike.
#[test]
fn a_pass_that_ended_is_followed_by_the_new_one() {
    let world = World::new("pass");
    let home = HomeLine {
        place: Place {
            keys: Arc::new(Keys::fixed(&world.home).unwrap()),
            registry: Weak::new(),
            relays: vec![Server::at(&world.url)],
            dir: world.dir.clone(),
            port: Some(0),
            visits: Arc::new(Visits::new(
                &world.dir,
                crate::controller::visits::moved(vec![]),
            )),
        },
        now: Mutex::default(),
        stop: Shutdown::new(),
    };
    let home = Arc::new(home);
    let pass = |address: &str, at: i64| {
        let line = For::Line(address.into());
        Pass::sign(&world.home, &home.place.relays[0].name, line, at).unwrap()
    };
    // One that ended a week ago still lets it knock (`pass::AWAY`).
    let ended = unix() - LINE_LIFE - daedalus_core::meeting::pass::AWAY - PASS_FRESH;
    let kept = Kept::load(&Files(world.dir.join("none")));
    let line = home.start(&kept, world.home.clone()).unwrap();
    line.set_relays(&[Relay {
        url: world.url.clone(),
        pass: Some(pass(&line.address(), ended)),
    }])
    .unwrap();
    until("the home is turned away", 20, || line.refused());
    until("the home is at the relay", 30, || {
        home.keep_up(&kept).unwrap();
        let line = home.now.lock_ok().on.as_ref().unwrap().line.clone();
        line.online(Duration::from_secs(1))
    });

    // A computer that knows the home by its relay alone.
    let key = world.home.public_key().to_bytes();
    let mut way = home.now.lock_ok().on.as_ref().unwrap().line.way();
    way.direct.clear();
    let told = |pass: Option<String>| Told {
        address: Some(Address::sign(&world.home, 1, vec![way.clone()]).unwrap()),
        relays: vec![Relay {
            url: world.url.clone(),
            pass,
        }],
        ..Told::default()
    };
    let node = daedalus_core::net::home::NodeLine::default();
    node.open(
        Arc::new(Files(world.dir.join("node").join(crate::line::FILE))),
        one(),
        Who::Computer,
    );
    std::fs::create_dir_all(world.dir.join("node")).unwrap();
    node.told(&key, told(None));
    assert!(node.link(&digest(&key)).is_none(), "called without a pass");
    let line = node.running().unwrap();
    let mine = line.address();
    node.told(&key, told(Some(pass(&mine, ended))));
    until("the computer is turned away", 20, || line.refused());
    node.told(&key, told(Some(pass(&mine, unix()))));
    // Nobody answers it here, the home knows no computer: what counts is that
    // the call was made with the new pass.
    assert!(node.link(&digest(&key)).is_none());
    let line = node.running().unwrap();
    assert!(line.online(Duration::from_secs(10)) && !line.old_pass());
    node.close();
    home.off();
}
