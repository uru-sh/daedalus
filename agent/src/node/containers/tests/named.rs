//! The program goes by its other name (node/moving/): what it made under the
//! first is gone before anything starts, wherever the power goes.

use super::*;
use crate::called::{pretend, pretend_bridge, NEW, OLD};

/// The folders two containers that run both have.
fn shared(f: &Fake) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let all = f.running().into_values().flat_map(|(_, args)| args);
    let mounts = all.filter_map(|a| Some(a.strip_prefix("--mount=")?.to_string()));
    mounts.filter(|m| !seen.insert(m.clone())).collect()
}

/// A start of the service, which has the plan already.
fn start(f: &Fake) {
    let mut r = f.runner();
    r.recover().unwrap();
    r.keep().unwrap();
}

#[test]
fn an_app_runs_once_after_the_name_changes() {
    for [first, then] in [[&OLD, &NEW], [&NEW, &OLD]] {
        let mut cuts = 0;
        for at in (1..).flat_map(|n| [(n, false), (n, true)]) {
            let f = Fake::new();
            let p = plan(&[("a", app("a", 'a')), ("b", app("b", 'b'))]);
            pretend_bridge(first);
            run(&f, &p).unwrap();
            let folders = f.0.borrow().folders.clone();
            // Another machine's of the same podman is nobody's here.
            let word = crate::node::containers::render::words().machine;
            let own = BTreeMap::from([(word.to_string(), "other".to_string())]);
            f.0.borrow_mut().networks.insert("theirs".into(), own);

            pretend_bridge(then);
            {
                let mut w = f.0.borrow_mut();
                (w.step, w.cut) = (0, Some(at));
            }
            let was_cut = catch_unwind(AssertUnwindSafe(|| start(&f))).is_err();
            assert_eq!(shared(&f), Vec::<String>::new(), "{at:?}");
            f.0.borrow_mut().cut = None;
            if was_cut {
                start(&f);
            }
            let begins = crate::node::containers::render::words().first;
            let runs = f.running();
            assert_eq!(runs.len(), 2, "{at:?}: {runs:?}");
            assert!(
                runs.keys().all(|n| n.starts_with(begins)),
                "{at:?}: {runs:?}"
            );
            let w = f.0.borrow();
            assert_eq!(w.boxes.len(), 2, "{at:?}");
            let nets: Vec<_> = w
                .networks
                .keys()
                .filter(|n| !n.starts_with(begins))
                .collect();
            assert_eq!(nets, ["theirs"], "{at:?}");
            assert_eq!(w.folders, folders, "{at:?}");
            if !was_cut {
                break;
            }
            cuts += 1;
        }
        assert!(cuts > 10, "only {cuts} cuts were met");
    }
}

/// Before the release that is the bridge, what somebody else has under that name is
/// theirs.
#[test]
fn what_somebody_calls_uru_stays_while_it_is_off() {
    let f = Fake::new();
    let p = plan(&[("a", app("a", 'a'))]);
    pretend_bridge(&NEW);
    run(&f, &p).unwrap();
    let theirs = |f: &Fake| {
        let w = f.0.borrow();
        let names = |all: Vec<&String>| all.iter().filter(|n| n.starts_with("uru")).count();
        (
            names(w.boxes.keys().collect()),
            names(w.networks.keys().collect()),
        )
    };
    let before = theirs(&f);
    assert!(before.0 > 0 && before.1 > 0);
    pretend(&OLD);
    start(&f);
    assert_eq!(theirs(&f), before);
}

/// Its folder there has a word of its own, as the apps' folder has: the program's
/// name changes, and nothing is renamed on a person's disk.
#[test]
fn a_library_on_another_disk_stays_where_it_is() {
    for [first, then] in [[&OLD, &NEW], [&NEW, &OLD]] {
        pretend_bridge(first);
        let f = disks::with_disk();
        disks::carry(&f, &disks::put('1', "films-1")).unwrap();
        let before = {
            let w = f.0.borrow();
            (w.folders.clone(), w.places.clone(), w.data.by.clone())
        };
        pretend_bridge(then);
        start(&f);
        assert_eq!(f.running().len(), 2);
        // Asked for again, it is known as the one that is there.
        disks::carry(&f, &disks::put('1', "films-1")).unwrap();
        let w = f.0.borrow();
        assert_eq!(w.folders, before.0);
        assert_eq!(w.places, before.1);
        assert_eq!(w.data.by, before.2);
    }
}
