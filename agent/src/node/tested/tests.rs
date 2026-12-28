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

fn from(lists: &Lists) -> &str {
    &lists.now().made[..10]
}

#[test]
fn the_list_it_was_built_with_is_good_from_the_first_minute() {
    let shipped = Lists::new(None, &keys());
    assert!(!shipped.now().things.is_empty());
    let said = computer(None).said(NOW);
    assert_eq!(said, "The tested versions of apps are those of 1 May 2026.");
}

#[test]
fn a_later_list_with_our_signature_counts_and_is_kept_as_it_came() {
    let lists = Mutex::new(computer(None));
    let name = format!("daedalus-tested-{}", std::process::id());
    let file = std::env::temp_dir().join(name);
    let came = by(&[1], &text("2026-05-10", "2026-08-08"));
    assert!(look(&lists, &ours(), &came, &file));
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
    assert_eq!(lists.lock_ok().take(&came, &ours()), Ok(false));
}

/// While a key is changed for another, a list has both signatures.
#[test]
fn one_signature_of_ours_is_enough() {
    let came = by(&[9, 2], &text("2026-05-10", "2026-08-08"));
    assert_eq!(computer(None).take(&came, &ours()), Ok(true));
}

#[test]
fn an_agent_newer_than_the_list_it_was_given_uses_its_own() {
    let mut all = computer(None);
    let old = by(&[1], &text("2026-04-01", "2026-06-30"));
    assert_eq!(all.take(&old, &ours()), Ok(true));
    assert_eq!(from(&all), "2026-05-01");
    assert_eq!(
        all.said(NOW),
        "The tested versions of apps are those of 1 May 2026."
    );
}

#[test]
fn what_is_not_to_be_trusted_is_thrown_away_and_said() {
    let newer = text("2026-06-01", "2026-08-30");
    let good = by(&[1], &text("2026-05-10", "2026-08-08"));
    let changed = [&by(&[1], &newer)[..], b" "].concat();
    let release = {
        let what = [b"daedalus agent release v1\0", newer.as_bytes()].concat();
        let line = hex::encode(key(1).sign(&what).to_bytes());
        format!("{line}\n\n{newer}").into_bytes()
    };
    let other = "The newest list of tested versions is signed by someone who is not Daedalus, so \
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
        all.take(&good, &ours()).unwrap();
        assert_eq!(all.take(&came, &ours()), Err(why));
        assert_eq!(from(&all), "2026-05-10");
        let stays = "The one of 10 May 2026 is used.";
        assert_eq!(all.said(NOW), format!("{said} {stays}"));
        // The next good one takes the words back.
        all.take(&good, &ours()).unwrap();
        assert!(all.said(NOW).starts_with("The tested versions"));
    }
}

/// An old list is still the best there is: it goes on, and says so.
#[test]
fn an_old_list_is_used_and_said() {
    let mut all = computer(None);
    let came = by(&[1], &text("2026-05-10", "2026-05-19"));
    all.take(&came, &ours()).unwrap();
    assert_eq!(from(&all), "2026-05-10");
    assert_eq!(
        all.said(NOW),
        "There is no news about tested versions since 10 May 2026. Your apps go on as they are."
    );
    assert!(all
        .said("2026-05-19T23:00:00Z")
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
