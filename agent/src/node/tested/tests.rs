//! What a computer does with a list that comes, with keys made for the test.

use super::*;
use ed25519_dalek::{Signer, SigningKey};

const NOW: &str = "2026-05-20T00:00:00Z";

fn key(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

fn ours() -> Vec<VerifyingKey> {
    vec![key(1).verifying_key(), key(2).verifying_key()]
}

fn text(made: &str, until: &str) -> String {
    format!(r#"{{"format":1,"made":"{made}T10:00:00Z","until":"{until}","things":{{}}}}"#)
}

fn by(keys: &[u8], text: &str) -> Vec<u8> {
    let what = [CONTEXT, text.as_bytes()].concat();
    let lines = keys
        .iter()
        .map(|n| hex::encode(key(*n).sign(&what).to_bytes()));
    let head: Vec<_> = lines.collect();
    format!("{}\n\n{text}", head.join("\n")).into_bytes()
}

/// A computer whose agent was built with the list of 1 May 2026.
fn computer(kept: Option<&[u8]>) -> Lists {
    let mut all = Lists::new(kept, &ours());
    let first = text("2026-05-01", "2026-07-30");
    all.built_in = Arc::new(List::read(first.as_bytes()).unwrap());
    all
}

fn take(all: &mut Lists, came: &[u8]) -> Result<bool, Refused> {
    all.take(open(came, &ours()), NOW)
}

fn from(lists: &Lists) -> &str {
    &lists.now().made[..10]
}

#[test]
fn the_list_it_was_built_with_is_good_from_the_first_minute() {
    let shipped = Lists::new(None, &keys());
    assert!(!shipped.now().things.is_empty());
    let said = computer(None).said(NOW, true);
    assert_eq!(said, "The tested versions of apps are those of 1 May 2026.");
}

#[test]
fn a_later_list_with_our_signature_counts_and_is_kept_as_it_came() {
    let lists = Mutex::new(computer(None));
    let name = format!("daedalus-tested-{}", std::process::id());
    let file = std::env::temp_dir().join(name);
    let came = by(&[1], &text("2026-05-10", "2026-08-08"));
    assert!(look(&lists, ours, &came, &file));
    assert_eq!(from(&lists.lock_ok()), "2026-05-10");
    let kept = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(kept, came);
    // After a start it is checked again, and counts.
    assert_eq!(from(&computer(Some(&kept))), "2026-05-10");
    // Damaged since, or its key is not ours any more: the first one.
    let mut damaged = kept.clone();
    *damaged.last_mut().unwrap() = b' ';
    assert_eq!(from(&computer(Some(&damaged))), "2026-05-01");
    let gone = Lists::new(Some(&kept), &[key(3).verifying_key()]);
    assert!(gone.given.is_none());
    // The same one the next day is no news, and no fault.
    assert_eq!(take(&mut lists.lock_ok(), &came), Ok(false));
}

/// While a key is changed for another, a list has both signatures.
#[test]
fn one_signature_of_ours_is_enough() {
    let came = by(&[9, 2], &text("2026-05-10", "2026-08-08"));
    assert_eq!(take(&mut computer(None), &came), Ok(true));
}

#[test]
fn an_agent_newer_than_the_list_it_was_given_uses_its_own() {
    let mut all = computer(None);
    let old = by(&[1], &text("2026-04-01", "2026-06-30"));
    assert_eq!(take(&mut all, &old), Ok(true));
    assert_eq!(from(&all), "2026-05-01");
    assert_eq!(
        all.said(NOW, true),
        "The tested versions of apps are those of 1 May 2026."
    );
}

#[test]
fn what_is_not_to_be_trusted_is_thrown_away_and_said() {
    let newer = text("2026-06-01", "2026-08-30");
    let good = by(&[1], &text("2026-05-10", "2026-08-08"));
    let changed = [&by(&[1], &newer)[..], b" "].concat();
    let release = {
        let what = [crate::node::update::MANIFEST_CONTEXT, newer.as_bytes()].concat();
        let line = hex::encode(key(1).sign(&what).to_bytes());
        format!("{line}\n\n{newer}").into_bytes()
    };
    let other = "The newest list of tested versions is damaged or was not signed by Daedalus, so \
                 it was thrown away.";
    let cases: [(Vec<u8>, Refused, &str); 8] = [
        (
            newer.clone().into_bytes(),
            Refused::NotSigned,
            "The newest list of tested versions is not signed, so it was thrown away.",
        ),
        (
            b"<html>Sign in to the hotel</html>".to_vec(),
            Refused::NotSigned,
            "The newest list of tested versions is not signed, so it was thrown away.",
        ),
        (by(&[3], &newer), Refused::AnotherKey, other),
        (changed, Refused::AnotherKey, other),
        // Ours, of something else.
        (release, Refused::AnotherKey, other),
        (
            by(&[1], "{\"format\":1}"),
            Refused::Unreadable,
            "The newest list of tested versions cannot be read, so it was thrown away.",
        ),
        (
            by(&[1], "{\"format\":2,\"all\":\"new\"}"),
            Refused::AnotherFormat,
            "The newest list of tested versions is for a newer Daedalus, which this computer \
             does not have yet.",
        ),
        (
            by(&[1], &text("2026-05-09", "2026-08-07")),
            Refused::Older,
            "This computer was given a list of tested versions that is older than the one it \
             has, so it was thrown away.",
        ),
    ];
    for (came, why, said) in cases {
        let mut all = computer(None);
        take(&mut all, &good).unwrap();
        assert_eq!(take(&mut all, &came), Err(why));
        assert_eq!(from(&all), "2026-05-10");
        let stays = "The one of 10 May 2026 is used.";
        assert_eq!(all.said(NOW, true), format!("{said} {stays}"));
        // The next good one takes the words back.
        take(&mut all, &good).unwrap();
        assert!(all.said(NOW, true).starts_with("The tested versions"));
    }
}

/// An old list is still the best there is: it goes on, and says so.
#[test]
fn an_old_list_is_used_and_said() {
    let mut all = computer(None);
    let came = by(&[1], &text("2026-05-10", "2026-05-19"));
    take(&mut all, &came).unwrap();
    assert_eq!(from(&all), "2026-05-10");
    assert_eq!(
        all.said(NOW, true),
        "There is no news about tested versions since 10 May 2026. Your apps go on as they are."
    );
    assert!(all
        .said("2026-05-19T23:00:00Z", true)
        .starts_with("The tested versions"));
}

/// What nix/tested/sign.sh writes (nix/tests/tested/sign-test.sh makes these
/// very bytes) is what is read here.
#[test]
fn the_script_that_signs_and_this_agree() {
    let came = include_bytes!("by-the-script.signed");
    for n in [1, 2] {
        let list = open(came, &[key(n).verifying_key()]).unwrap();
        assert_eq!(list.made, "2026-05-28T20:26:40Z");
        assert_eq!(list.until, "2026-08-26");
        assert_eq!(list.things["notes"].now.version, "2");
    }
    assert_eq!(
        open(came, &[key(3).verifying_key()]),
        Err(Refused::AnotherKey)
    );
}

/// One signing with a wrong clock would make every true list after it an old one.
#[test]
fn a_list_from_a_day_to_come_is_thrown_away() {
    let mut all = computer(None);
    for made in ["2099-01-01", "2026-05-21"] {
        let came = by(&[1], &text(made, "2099-04-01"));
        assert_eq!(take(&mut all, &came), Err(Refused::NotYet), "{made}");
    }
    assert_eq!(
        all.said(NOW, true),
        "The newest list of tested versions is from a day that has not come yet by this \
         computer’s clock, so it was thrown away. The one of 1 May 2026 is used."
    );
    // Ten hours ahead: a clock in another zone.
    let near = by(&[1], &text("2026-05-20", "2026-08-08"));
    assert_eq!(take(&mut all, &near), Ok(true));
}

/// Each is checked over the whole list.
#[test]
fn only_the_first_signatures_are_looked_at() {
    let list = text("2026-05-10", "2026-08-08");
    assert!(open(&by(&[9, 9, 9, 1], &list), &ours()).is_ok());
    assert_eq!(
        open(&by(&[9, 9, 9, 9, 1], &list), &ours()),
        Err(Refused::AnotherKey)
    );
}

/// The pages and the runner wait for the lock: signatures are checked without it.
#[test]
fn a_list_is_checked_before_the_lock_is_taken() {
    let lists = Mutex::new(computer(None));
    let keys = || {
        assert!(lists.try_lock().is_ok());
        ours()
    };
    let nowhere = Path::new("/nowhere/tested");
    assert!(!look(&lists, keys, b"x", nowhere));
}

/// The key of a release opens no list, and the other way about.
#[test]
fn the_keys_of_the_list_are_its_own() {
    let release = crate::node::update::verifying_keys().unwrap();
    let own = keys_of(LIST_PUBLIC_KEYS).expect("64 hex digits each");
    assert!(own.iter().all(|k| !release.contains(k)));
}

/// Until there is a key nothing is taken, and that is no fault.
#[test]
fn without_a_key_the_built_in_list_is_the_one() {
    let came = by(&[1], &text("2026-05-10", "2026-08-08"));
    assert_eq!(open(&came, &[]), Err(Refused::AnotherKey));
    let all = Lists::new(Some(&came), &[]);
    assert!(all.given.is_none());
    for now in [NOW, "2027-05-20T00:00:00Z"] {
        assert_eq!(
            computer(None).said(now, false),
            "The tested versions of apps are those of 1 May 2026. Newer ones come with a new \
             version of Daedalus."
        );
    }
}
