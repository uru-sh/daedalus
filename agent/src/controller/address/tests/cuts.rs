//! Cut off after each request to Cloudflare, heard there or not; and run again.

use super::*;

fn cut_at(n: usize, done: bool) -> Home {
    let h = home();
    let asked = h.at.state.lock().unwrap().asked;
    h.at.state.lock().unwrap().cut = Some((asked + n, done));
    h
}

#[test]
fn a_run_that_was_cut_anywhere_is_finished_by_the_next() {
    let mut cuts = 0;
    for done in [true, false] {
        for n in 1.. {
            let mut h = cut_at(n, done);
            let theirs = h.at.record('b', "A", "house.example.com", "192.0.2.1", "");
            let first = h.show("photos");
            if first.error.is_none() {
                break;
            }
            cuts += 1;
            // Nothing is open, and after a start of the home too.
            assert!(h.open().is_empty(), "{n}: {first:?}");
            h.starts_again("this");
            h.look();
            assert!(h.open().is_empty());
            h.at.state.lock().unwrap().cut = None;
            good(&h.show("photos"));
            let (names, tunnels) = h.at.stands();
            assert_eq!((names.len(), tunnels.len()), (1, 1), "{n} {done}");
            assert_eq!(h.open(), ["photos"]);
            assert!(h.at.has(&theirs));
        }
    }
    assert!(cuts > 12, "{cuts}");
}

#[test]
fn a_removal_that_was_cut_anywhere_is_finished_by_the_next() {
    let mut cuts = 0;
    for done in [true, false] {
        for n in 1.. {
            let mut h = home();
            let theirs = h.at.record('b', "A", "house.example.com", "192.0.2.1", "");
            good(&h.show("photos"));
            h.all.close(&h, "photos").unwrap();
            let asked = h.at.state.lock().unwrap().asked;
            h.at.state.lock().unwrap().cut = Some((asked + n, done));
            if h.sweep(MINI).error.is_none() {
                break;
            }
            cuts += 1;
            h.starts_again("this");
            // It is known that something is left.
            assert!(!h.all.all().unwrap().1[MINI].left.is_empty(), "{n} {done}");
            h.at.state.lock().unwrap().cut = None;
            good(&h.sweep(MINI));
            assert_eq!(h.at.stands(), (vec![], vec![]), "{n} {done}");
            assert!(h.at.has(&theirs) && h.all.all().unwrap().1.is_empty());
        }
    }
    assert!(cuts > 8, "{cuts}");
}

/// The home went away between its last two words.
#[test]
fn open_at_the_front_and_not_in_the_rows_is_closed() {
    let h = home();
    good(&h.show("photos"));
    h.all
        .change(|kept| {
            kept.apps.get_mut("photos").unwrap().is = Is::Making;
            true
        })
        .unwrap();
    h.look();
    assert!(h.open().is_empty());
}

#[test]
fn closed_at_the_front_is_not_opened_by_itself() {
    let h = home();
    good(&h.show("photos"));
    h.world().apps.get_mut("photos").unwrap().open = false;
    h.look();
    h.look();
    assert!(h.open().is_empty() && h.rows().is_empty());
}

#[test]
fn a_computer_without_its_tunnel_s_key_says_so() {
    let h = home();
    good(&h.show("photos"));
    h.world().runs.clear();
    h.look();
    assert!(h.all.seen(MINI).needs_key);
    good(&h.show("photos"));
    h.look();
    assert!(!h.all.seen(MINI).needs_key);
    assert_eq!(h.at.stands().1.len(), 1);
}
