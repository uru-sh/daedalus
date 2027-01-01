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

/// A real computer: what it believes is its own to say.
fn computer(dir: &Path, name: &str) -> (PathBuf, crate::node::who::NodeWho) {
    let own = dir.join(name);
    std::fs::create_dir_all(&own).unwrap();
    let who = crate::node::who::NodeWho::default();
    who.open(&own);
    (own, who)
}
fn talk(home: &Home, of: &Identity, pin: &[u8; 32], who: &crate::node::who::NodeWho) {
    for _ in 0..3 {
        let ask = who.ask(&mut None).unwrap();
        let (told, ..) = home.hear(&key(of), &ask).unwrap();
        who.told(pin, serde_json::to_value(told).unwrap()).unwrap();
    }
}
fn held(own: &Path) -> Who {
    who::load(own).unwrap().unwrap()
}

/// The server goes to the program of the new name, back a generation, where a recovery
/// key is made and a computer removed, and forward again. The list is one and the same,
/// so a computer that was off at any of it hears its home afterwards.
#[test]
fn a_list_stays_in_its_words_whatever_the_program_is_called() {
    use crate::called::{pretend, NEW, OLD};
    for off_first in [false, true] {
        pretend(&OLD);
        let dir = scratch("words");
        let [id, a, b, recovery, second] = [(); 5].map(|()| Identity::generate());
        let pin = crate::identity::digest(&key(&id));
        let (own, who) = computer(&dir, "a");
        let one = home(&dir, &id);
        one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
        one.name_recovery(None, Some(named(&recovery))).unwrap();
        talk(&one, &a, &pin, &who);
        let before = std::fs::read(dir.join(who::FILE)).unwrap();
        drop(one);

        pretend(&NEW);
        let one = home(&dir, &id);
        one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
        assert_eq!(std::fs::read(dir.join(who::FILE)).unwrap(), before);
        if !off_first {
            talk(&one, &a, &pin, &who);
        }
        drop(one);

        pretend(&OLD);
        let one = home(&dir, &id);
        one.name_recovery(None, Some(named(&second))).unwrap();
        talk(&one, &a, &pin, &who);
        one.refresh(|| Ok(set(&[&a]))).unwrap();
        if off_first {
            talk(&one, &a, &pin, &who);
        }
        drop(one);

        pretend(&NEW);
        let one = home(&dir, &id);
        talk(&one, &a, &pin, &who);
        assert_eq!(Some(held(&own).mark()), one.mark(), "off: {off_first}");
        assert!(!held(&own).is_new() && !held(&own).has(&key(&b)));
        assert_eq!(held(&own).recovery(), Some(key(&second)));
        assert_eq!(one.view().named, Some(named(&second)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Only a home that is made by the program of the new name has the new words; and a
/// list that was lost begins again in the words its computers hold, and is healed.
#[test]
fn a_home_has_the_words_it_was_made_with() {
    use crate::called::{pretend, NEW, OLD};
    for made_by in [&OLD, &NEW] {
        pretend(made_by);
        let dir = scratch("made");
        let [id, a, b, recovery] = [(); 4].map(|()| Identity::generate());
        let pin = crate::identity::digest(&key(&id));
        let (own, who) = computer(&dir, "a");
        let one = home(&dir, &id);
        one.name_recovery(None, Some(named(&recovery))).unwrap();
        one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
        talk(&one, &a, &pin, &who);
        assert_eq!(held(&own).is_new(), made_by.is_new());
        drop(one);
        pretend(&NEW);
        for lost in [None, Some("half a li")] {
            match lost {
                None => std::fs::remove_file(dir.join(who::FILE)).unwrap(),
                Some(text) => std::fs::write(dir.join(who::FILE), text).unwrap(),
            }
            let one = home(&dir, &id);
            one.refresh(|| Ok(set(&[&a]))).unwrap();
            talk(&one, &a, &pin, &who);
            one.refresh(|| Ok(set(&[&a]))).unwrap();
            talk(&one, &a, &pin, &who);
            assert_eq!(Some(held(&own).mark()), one.mark(), "{lost:?}");
            assert_eq!(held(&own).is_new(), made_by.is_new());
            assert!(!held(&own).has(&key(&b)), "a removed computer is let in");
            assert_eq!(held(&own).recovery(), Some(key(&recovery)));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    // One with computers and no list at all is an older one: theirs may know the old alone.
    let dir = scratch("made-older");
    let [id, a] = [(); 2].map(|()| Identity::generate());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&id, &a]))).unwrap();
    assert!(!held(&dir).is_new());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Somebody with a copy of the home's key begins its list in the other words, with a
/// recovery key of their own. Nobody takes that, so the real recovery key still counts.
#[test]
fn a_list_in_other_words_is_a_strangers() {
    use crate::called::{pretend, pretend_bridge, NEW, OLD};
    use daedalus_core::who::{NEW as NEW_WORDS, OLD as OLD_WORDS};
    for made_by in [&OLD, &NEW] {
        let dir = scratch("thief");
        let [id, a, recovery, evil, fresh] = [(); 5].map(|()| Identity::generate());
        let pin = crate::identity::digest(&key(&id));
        let (own, who) = computer(&dir, "a");
        pretend(made_by);
        let one = home(&dir, &id);
        one.name_recovery(None, Some(named(&recovery))).unwrap();
        one.refresh(|| Ok(set(&[&a]))).unwrap();
        talk(&one, &a, &pin, &who);
        let other = if made_by.is_new() {
            &OLD_WORDS
        } else {
            &NEW_WORDS
        };
        let t = who::now() + 60;
        let members = held(&own).members().to_vec();
        let first = Who::begin_under(other, &id, members, t).unwrap();
        let theirs = first
            .with_word(By::Holder, &id, &id, Some(key(&evil)), t + 1)
            .unwrap();
        pretend_bridge(made_by);
        for list in [&first, &theirs] {
            assert!(
                !who.take(&pin, &list.text()).unwrap(),
                "it believes a thief"
            );
            assert!(!says(&one, &a, Some(list.text())).1, "its home does");
        }
        one.new_key(&fresh, Some(&recovery)).unwrap();
        let said = one.list().unwrap().1.who.unwrap();
        assert!(who.take(&pin, &said).unwrap());
        assert_eq!(held(&own).holder(), key(&fresh));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Before the release that is the bridge: nobody takes one, nobody begins one, not
/// even who holds nothing yet.
#[test]
fn new_words_are_nobodys_while_it_is_off() {
    use daedalus_core::who::NEW as NEW_WORDS;
    crate::called::pretend(&crate::called::OLD);
    let dir = scratch("off");
    let [id, a] = [(); 2].map(|()| Identity::generate());
    let pin = crate::identity::digest(&key(&id));
    let (own, who) = computer(&dir, "a");
    let new = Who::begin_under(&NEW_WORDS, &id, vec![], who::now()).unwrap();
    assert!(who.take(&pin, &new.text()).is_err() && !own.join(who::FILE).exists());
    let one = home(&dir, &id);
    one.refresh(|| Ok(set(&[&a]))).unwrap();
    assert!(!held(&dir).is_new());
    let ask = Ask {
        who: Some(new.text()),
    };
    assert!(one.hear(&key(&a), &ask).is_err());
    // And what is written is what it was.
    let heard = std::fs::read_to_string(dir.join(HEARD_FILE)).unwrap();
    assert!(!heard.contains("new"), "{heard}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A server of a home that `uru` made goes back to a release that is not the bridge:
/// nobody is cut off, a removal is signed, another joins, and forward again all is the same.
#[test]
fn a_home_made_by_uru_goes_on_when_its_server_goes_back() {
    use crate::called::{pretend, NEW, OLD};
    for lost in [false, true] {
        let dir = scratch("went-back");
        let [id, fresh, a, b, c] = [(); 5].map(|()| Identity::generate());
        let pin = crate::identity::digest(&key(&id));
        let ((own, at_a), (_, at_b)) = (computer(&dir, "a"), computer(&dir, "b"));
        pretend(&NEW);
        let one = home(&dir, &id);
        one.refresh(|| Ok(set(&[]))).unwrap();
        one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
        talk(&one, &a, &pin, &at_a);
        talk(&one, &b, &pin, &at_b);
        one.new_key(&fresh, None).unwrap();
        talk(&one, &a, &pin, &at_a);
        talk(&one, &b, &pin, &at_b);
        drop(one);
        if lost {
            std::fs::remove_file(dir.join(who::FILE)).unwrap();
        }

        for went in [&OLD, &NEW] {
            pretend(went);
            // The start asks this file whether the host's record is this home's.
            if !lost {
                assert!(held(&dir).leads(&key(&id), &key(&fresh)));
            }
            let one = home(&dir, &fresh);
            // The computer starts with the older program too, or not.
            at_a.open(&own);
            one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
            assert!(held(&dir).is_new() && one.has_computer(&key(&a)));
            talk(&one, &a, &pin, &at_a);
            talk(&one, &b, &pin, &at_b);
            assert!(held(&dir).leads(&key(&id), &key(&fresh)), "lost: {lost}");
            let view = one.view();
            assert!(!view.overruled && view.without.is_empty(), "{view:?}");
            assert!(one.page(|_| true).without.is_empty());

            one.refresh(|| Ok(set(&[&a, &c]))).unwrap();
            assert!(one.has_computer(&key(&c)) && !one.has_computer(&key(&b)));
            talk(&one, &a, &pin, &at_a);
            assert!(!held(&own).has(&key(&b)), "a removed computer is let in");
            one.refresh(|| Ok(set(&[&a, &b]))).unwrap();
            talk(&one, &a, &pin, &at_a);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
