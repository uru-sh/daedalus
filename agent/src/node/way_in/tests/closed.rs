use super::super::heard::{Heard, Trouble};
use super::super::keep::{words, Keeper};
use super::super::State;
use super::{port_closed, state, Pretend, REGISTERED};
use crate::os::way_in::{line, Wall, ASKED_CLOSED, TUNNEL_CLOSED};

/// The line of 2026.12.2 when it has to ask first and that fails.
fn asked(error: &str) -> String {
    let said = "Bootstrap request failed; retrying";
    serde_json::json!({ "level": "warn", "error": error, "message": said }).to_string()
}

fn fetch(why: &str) -> String {
    asked(&format!(
        "fetch /v1/root-ca: Get \"https://api.cftunnel.com/v1/root-ca\": {why}"
    ))
}

const SWALLOWED: &str = "dial tcp 104.18.0.109:443: i/o timeout";

fn heard(wall: Wall, lines: &[String]) -> Option<Trouble> {
    let mut heard = Heard::behind(wall);
    lines.iter().for_each(|l| heard.line(l));
    heard.trouble
}

/// It asks for ever and tries no tunnel. Whose doing it is that no answer comes.
#[test]
fn what_it_has_to_ask_first_is_said_with_who_closes_it() {
    let ours = line(ASKED_CLOSED);
    for (wall, lines, trouble) in [
        (Wall::Whole, vec![fetch(SWALLOWED)], Trouble::AskingBlocked),
        (Wall::Whole, vec![ours, fetch(SWALLOWED)], Trouble::AsksMore),
        // A Mac's wall lets nothing out on 443, and has no look that says so.
        (Wall::Ports, vec![fetch(SWALLOWED)], Trouble::AsksMore),
        (
            Wall::Whole,
            vec![asked("/v1/root-ca returned HTTP 503")],
            Trouble::NotNow,
        ),
        (
            Wall::Whole,
            vec![fetch(
                "dial tcp: lookup api.cftunnel.com on 1.0.0.1:53: i/o timeout",
            )],
            Trouble::Offline,
        ),
        (
            Wall::Whole,
            vec![fetch(
                "dial tcp 104.18.0.109:443: connect: network is unreachable",
            )],
            Trouble::Offline,
        ),
    ] {
        assert_eq!(heard(wall, &lines), Some(trouble), "{lines:?}");
    }
    // Closed, and not asked for: nobody hears of it.
    assert_eq!(heard(Wall::Whole, &[line(ASKED_CLOSED)]), None);
}

#[test]
fn asking_in_vain_is_said_for_as_long_as_it_lasts() {
    for (wall, is, part) in [
        (Wall::Whole, State::Blocked, "port 443"),
        (Wall::Ports, State::NeedsUpdate, words(State::NeedsUpdate)),
    ] {
        let (mut k, mut m) = (Keeper::new(wall), Pretend::new());
        k.look(&mut m);
        // Given up and started again and again, it is never "has stopped".
        for _ in 0..200 {
            m.says = vec![fetch(SWALLOWED)];
            m.now += 2;
            let r = k.look(&mut m).unwrap();
            assert!([is, State::Starting].contains(&r.state), "{r:?}");
            assert!(r.state == State::Starting || r.said.contains(part), "{r:?}");
        }
        assert!(m.started() > 1);
    }
}

/// The look before the start found every address of today closed by this computer.
#[test]
fn a_wall_that_is_old_is_not_laid_on_the_network() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    m.starts = Err("the look failed".into());
    m.says = vec![line(TUNNEL_CLOSED)];
    let r = k.look(&mut m).unwrap();
    assert_eq!(r.state, State::NeedsUpdate);
    assert!(r.said.contains("Daedalus needs an update"), "{}", r.said);
    assert!(!r.said.contains("this network"), "{}", r.said);
    // It is tried again, and then it may be open.
    m.starts = Ok(());
    super::until_started(&mut k, &mut m);
    m.says = port_closed();
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Blocked));
    m.says = vec![REGISTERED.into()];
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Connected));
}
