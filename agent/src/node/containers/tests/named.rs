//! The program goes by its other name (node/moving/): what it made under the
//! first is gone before anything starts, wherever the power goes.

use super::*;
use crate::called::{pretend, NEW, OLD};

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
            pretend(first);
            run(&f, &p).unwrap();
            let folders = f.0.borrow().folders.clone();
            // Another machine's of the same podman is nobody's here.
            let word = crate::node::containers::render::words().machine;
            let own = BTreeMap::from([(word.to_string(), "other".to_string())]);
            f.0.borrow_mut().networks.insert("theirs".into(), own);

            pretend(then);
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
