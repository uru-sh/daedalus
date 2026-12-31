use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("daedalus-home-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
fn key(id: &Identity) -> [u8; 32] {
    *id.public_key().as_bytes()
}
fn named(id: &Identity) -> Named {
    Named {
        key: Bytes32(key(id)),
        person: 1,
        name: "ana".into(),
        digest: Bytes32([7; 32]),
    }
}
fn set(of: &[&Identity]) -> Vec<Belongs> {
    let one = |id: &&Identity| Belongs {
        key: key(id),
        device: false,
        name: format!("computer {}", &id.public_key_hex()[..4]),
        owner: None,
    };
    of.iter().map(one).collect()
}
fn home(dir: &Path, id: &Identity) -> Home {
    Home::open(dir, Arc::new(Keys::fixed(id).unwrap()))
}
fn says(home: &Home, id: &Identity, who: Option<String>) -> (Told, bool) {
    let (told, _, taken) = home.hear(&key(id), &Ask { who }).unwrap();
    (told, taken)
}
/// The computer takes whatever the home answers, and says so.
fn follows(home: &Home, id: &Identity, held: &mut Option<String>) {
    let (told, _) = says(home, id, held.clone());
    if told.who.is_some() {
        *held = told.who;
        says(home, id, held.clone());
    }
}

#[test]
fn a_removal_waits_for_whoever_has_not_heard_and_says_for_whom() {
    let dir = scratch("waits");
    let [id, a, b, old, c] = [(); 5].map(|()| Identity::generate());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&a, &b, &old, &c]))).unwrap();
    // Nobody said anything yet: every one of them is said to hold none.
    assert_eq!(one.view().without.len(), 4);
    let (mut with_a, mut with_b) = (None, None);
    follows(&one, &a, &mut with_a);
    follows(&one, &b, &mut with_b);
    assert_eq!(one.view().without.len(), 2);
    assert!(one.view().removed.is_empty());

    // `c` goes while `b` is off.
    one.refresh(|| Ok(set(&[&a, &b, &old]))).unwrap();
    assert!(!one.has_computer(&key(&c)));
    follows(&one, &a, &mut with_a);
    let waits = |home: &Home| {
        let view = home.view();
        let [one] = &view.removed[..] else {
            panic!("{:?}", view.removed)
        };
        assert_eq!(one.name, set(&[&c])[0].name);
        assert!(one.at > 0);
        one.by.clone()
    };
    assert_eq!(waits(&one), [key(&b)]);
    // Still so after a restart, and one that says the old list again.
    drop(one);
    let one = home(&dir, &id);
    says(&one, &b, with_b.clone());
    assert_eq!(waits(&one), [key(&b)]);
    // It is back: over, though a computer of before this card holds none.
    follows(&one, &b, &mut with_b);
    assert!(one.view().removed.is_empty());
    assert_eq!(one.view().without, [key(&old)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_same_set_is_signed_once() {
    let dir = scratch("once");
    let [id, a] = [(); 2].map(|()| Identity::generate());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&a]))).unwrap();
    let mark = one.mark();
    one.refresh(|| Ok(set(&[&a, &a]))).unwrap();
    assert_eq!(one.mark(), mark);
    assert!(one.refresh(|| bail!("the store is away")).is_err());
    assert_eq!(one.mark(), mark);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The home's files are gone, or of last month: the words come back from the
/// first computer that has them, and every computer follows again.
#[test]
fn a_home_that_lost_its_list_has_it_back_from_a_computer() {
    let dir = scratch("lost");
    let [id, a, b, recovery] = [(); 4].map(|()| Identity::generate());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
    let old = std::fs::read(dir.join(who::FILE)).unwrap();
    one.name_recovery(None, Some(named(&recovery))).unwrap();
    let (mut with_a, mut with_b) = (None, None);
    follows(&one, &a, &mut with_a);
    follows(&one, &b, &mut with_b);
    drop(one);

    for file in [None, Some(old), Some(b"half a li".to_vec())] {
        match file {
            None => std::fs::remove_file(dir.join(who::FILE)).unwrap(),
            Some(text) => std::fs::write(dir.join(who::FILE), text).unwrap(),
        }
        let one = home(&dir, &id);
        one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
        assert_eq!(one.view().recovery, None);
        // One that has begun with the new list goes on from there as well.
        let begun = one.list().unwrap().1.who.unwrap();
        let (told, taken) = says(&one, &a, with_a.clone());
        assert!(taken);
        assert_eq!(one.view().recovery, Some(key(&recovery)));
        assert!(!one.view().overruled);
        let now = one.list().unwrap().1.who.unwrap();
        if told.who.is_some() {
            with_a = told.who;
        }
        let (begun, now) = (Who::read(&begun).unwrap(), Who::read(&now).unwrap());
        assert!(now.beats(&begun) || (now.restores(&begun) && now.number() > begun.number()));
        follows(&one, &b, &mut with_b);
        assert_eq!(with_b, one.list().unwrap().1.who);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Stolen, or a copy of its disk: it holds the settings and its own key, and
/// the recovery key has named another since.
#[test]
fn an_overruled_home_signs_nothing_until_the_recovery_key_says_so() {
    let dir = scratch("overruled");
    let [id, other, a, recovery, wrong] = [(); 5].map(|()| Identity::generate());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&a]))).unwrap();
    // A key nobody named says nothing.
    let next = Some(named(&other));
    let e = one
        .name_recovery(Some(&recovery), next.clone())
        .unwrap_err();
    assert_eq!(e.to_string(), WRONG_KEY);
    one.name_recovery(None, Some(named(&recovery))).unwrap();
    assert_eq!(one.view().named, Some(named(&recovery)));
    let e = one.name_recovery(Some(&wrong), next).unwrap_err();
    assert_eq!(e.to_string(), WRONG_KEY);
    assert!(one.recovers(&key(&recovery)) && !one.recovers(&key(&wrong)));

    let ours = Who::read(&one.list().unwrap().1.who.unwrap()).unwrap();
    let away = ours.with_word(By::Recovery, &recovery, &other, ours.recovery(), 0);
    let (_, taken) = says(&one, &a, Some(away.unwrap().text()));
    assert!(taken && one.view().overruled);
    let mark = one.mark();
    one.refresh(|| Ok(set(&[&a, &wrong]))).unwrap();
    assert_eq!(one.mark(), mark, "it signed a list");
    assert_eq!(
        one.name_recovery(None, None).unwrap_err().to_string(),
        OVERRULED
    );
    assert!(one.new_key(&wrong, None).is_err());
    // With the recovery key it holds them again.
    one.name_recovery(Some(&recovery), Some(named(&recovery)))
        .unwrap();
    assert!(!one.view().overruled);
    one.refresh(|| Ok(set(&[&a, &wrong]))).unwrap();
    assert!(one.has_computer(&key(&wrong)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_said_strictly_and_never_replaced_by_noise() {
    let dir = scratch("noise");
    let [id, a, stranger] = [(); 3].map(|()| Identity::generate());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&a]))).unwrap();
    let mark = one.mark();
    let foreign = Who::begin(&stranger, vec![], u64::MAX / 2).unwrap();
    assert!(!says(&one, &a, Some(foreign.text())).1);
    // It holds none of ours, so it is one of those without.
    assert_eq!(one.view().without, [key(&a)]);
    for bad in ["", "{}", &"x".repeat(daedalus_core::who::MAX + 1)] {
        let ask = Ask {
            who: Some(bad.into()),
        };
        assert!(one.hear(&key(&a), &ask).is_err());
    }
    assert_eq!(one.mark(), mark);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The home starts under its new name: the computers it had hold the new list
/// after one word each, and none of them joins again. Then it goes on as before.
#[test]
fn a_home_under_its_new_name_keeps_its_computers() {
    let dir = scratch("renamed");
    let [id, a, b, recovery] = [(); 4].map(|()| Identity::generate());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
    one.name_recovery(None, Some(named(&recovery))).unwrap();
    // Two real computers: what each believes is its own to say.
    let pin = crate::identity::digest(&key(&id));
    let computers = [&a, &b].map(|id| {
        let own = dir.join(id.public_key_hex());
        std::fs::create_dir_all(&own).unwrap();
        let who = crate::node::who::NodeWho::default();
        who.open(&own);
        (key(id), own, who)
    });
    let talk = |home: &Home| {
        for (key, _, who) in &computers {
            for _ in 0..2 {
                let ask = who.ask(&mut None).unwrap();
                let (told, ..) = home.hear(key, &ask).unwrap();
                who.told(&pin, serde_json::to_value(told).unwrap()).unwrap();
            }
        }
    };
    talk(&one);
    let old = one.mark();
    drop(one);

    crate::called::pretend(&crate::called::NEW);
    let one = home(&dir, &id);
    let new = one.mark();
    assert_ne!(new, old);
    assert_eq!(one.view().named, Some(named(&recovery)));
    talk(&one);
    assert!(one.view().without.is_empty(), "{:?}", one.view());
    for (_, own, _) in &computers {
        assert_eq!(who::load(own).unwrap().map(|w| w.mark()), new);
    }
    // Once, and what is signed after it is taken as well.
    drop(one);
    let one = home(&dir, &id);
    assert_eq!(one.mark(), new);
    one.refresh(|| Ok(set(&[&a]))).unwrap();
    talk(&one);
    let held = who::load(&computers[0].1).unwrap().unwrap();
    assert!(!held.has(&key(&b)) && held.recovery() == Some(key(&recovery)));
    let _ = std::fs::remove_dir_all(&dir);
}
