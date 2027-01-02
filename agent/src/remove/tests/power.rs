//! The power goes in the middle of a removal, and it is asked again.

use std::panic::{catch_unwind, AssertUnwindSafe};

use super::*;

#[test]
fn a_power_cut_on_linux_is_finished_when_asked_again() {
    a_power_cut("linux");
}

#[test]
fn a_power_cut_on_a_mac_is_finished_when_asked_again() {
    a_power_cut("macos");
}

#[test]
fn a_power_cut_on_windows_is_finished_when_asked_again() {
    a_power_cut("windows");
}

/// Before every line of the list, with either answer.
fn a_power_cut(which: &str) {
    {
        for choice in [Choice::KeepData, Choice::Everything] {
            let whole = disk(which);
            whole.go(choice, &mut Fake::default()).unwrap();
            let whole = whole.left();
            let mut told = 0;
            for at in 0.. {
                let d = disk(which);
                CUT.set(Some(at));
                let mut tell = || {
                    told += 1;
                    "told".to_string()
                };
                let cut = catch_unwind(AssertUnwindSafe(|| {
                    go(&d.w, &d.things(), choice, &mut Fake::default(), &mut tell).unwrap()
                }));
                CUT.set(None);
                if cut.is_ok() {
                    break;
                }
                // Until its own word goes, it is known what was chosen.
                if d.w.config.join(MARKER).exists() {
                    assert_eq!(
                        look(&d.w, &d.things(), &Fake::default(), None).began,
                        Some(choice)
                    );
                }
                let mut never = || "told twice".to_string();
                let marked = marker(&d.w.config).is_some();
                let again = go(&d.w, &d.things(), choice, &mut Fake::default(), &mut never);
                assert_eq!(again.unwrap(), Outcome::default(), "{which} {at}");
                assert_eq!(d.left(), whole, "{which} cut before line {at}");
                assert!(marked || at > 10);
            }
            assert!(told > 20);
        }
    }
}
