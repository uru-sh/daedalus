//! What becomes of a secret that was made here: its app goes, or is another.

use super::*;

/// A home of 0.51.0: the file of the chat's secret names a variable, and the
/// chat of its folder asks for the secret itself. The same value, never another.
#[test]
fn a_secret_keeps_its_value_when_its_app_calls_it_by_another_name() {
    let f = Fake::new();
    run(&f, &plan(&[("a", locked("a", 'a'))])).unwrap();
    let made = f.0.borrow().secrets["a/own"].clone();
    let value = made.trim().strip_prefix("KEY=").unwrap();
    let mut now = app("a", 'a');
    now["secrets"] = json!({"own": {"source": "generated", "variable": "VALUE"}});
    now["runs"]["web"]["environment"] = json!({"KEY": [{"secret": "own"}]});
    run(&f, &plan(&[("a", now)])).unwrap();
    assert_eq!(f.0.borrow().secrets["a/own"], made);
    let env = f.0.borrow().boxes["daedalus-a.web"].env.clone();
    assert_eq!(env, Some(format!("KEY={value}\n")));
}

#[test]
fn a_made_secret_that_is_gone_stops_its_app_and_no_other_is_made() {
    let f = Fake::new();
    let p = plan(&[("a", locked("a", 'a')), ("b", locked("b", 'b'))]);
    run(&f, &p).unwrap();
    let was = f.0.borrow().secrets["a/own"].clone();
    let other = f.born("daedalus-b.web");
    assert_eq!(f.0.borrow().notes.len(), 2);

    // Gone, or emptied; on its own look or given the plan again.
    let words = "Its secret \"own\" is missing. Daedalus made it on 3 May 2026 and will not make another, because the old one opens what the app has kept. Bring /s/a/own.env back from a copy, and the app starts by itself.";
    for left in [None, Some("KEY=\n")] {
        f.0.borrow_mut().secrets.remove("a/own");
        let left = left.map(|l| ("a/own".to_string(), l.to_string()));
        f.0.borrow_mut().secrets.extend(left);
        let mut r = f.runner();
        r.keep().unwrap();
        assert_eq!(r.waiting["a"], words);
        assert_eq!(r.waiting.len(), 1);
        let seen = report(&mut r, None);
        assert_eq!(seen.apps[0].waiting.as_deref(), Some(words));
        assert!(!seen.well());
        r.check(&p).unwrap();
        assert_eq!(r.waits(&p).unwrap()["a"], words);
        r.apply().unwrap();
        assert_eq!(r.waiting["a"], words);
        assert_eq!(f.running().keys().collect::<Vec<_>>(), ["daedalus-b.web"]);
        assert_eq!(f.born("daedalus-b.web"), other);
        assert_eq!(f.0.borrow().minted, 2);
    }
    // A plan that changes another app goes on without it.
    let next = plan(&[("a", locked("a", 'a')), ("b", locked("b", 'c'))]);
    run(&f, &next).unwrap();
    assert_eq!(f.running()["daedalus-b.web"].0, image('c'));

    // A note that does not say when is still a note.
    f.0.borrow_mut().notes.insert("a/own".into(), String::new());
    let mut r = f.runner();
    r.keep().unwrap();
    assert!(r.waiting["a"].contains("Daedalus made it and will not"));

    // Brought back: it runs again, with the same value.
    f.0.borrow_mut().secrets.insert("a/own".into(), was.clone());
    r.keep().unwrap();
    assert!(r.waiting.is_empty());
    assert!(f.running().contains_key("daedalus-a.web"));
    let env = f.0.borrow().boxes["daedalus-a.web"].env.clone();
    assert_eq!(env, Some(was));
    assert_eq!(f.0.borrow().minted, 2);
}

#[test]
fn a_secret_from_before_its_note_is_kept_and_noted_once() {
    let f = Fake::new();
    let p = plan(&[("a", locked("a", 'a'))]);
    let old = ("a/own".to_string(), "KEY=old\n".to_string());
    f.0.borrow_mut().secrets.extend([old]);
    // No note can be written: the app runs, and it is tried again.
    f.0.borrow_mut().no_notes = true;
    run(&f, &p).unwrap();
    let born = f.born("daedalus-a.web");
    assert!(f.0.borrow().notes.is_empty());
    f.0.borrow_mut().no_notes = false;
    f.runner().keep().unwrap();
    assert_eq!(f.0.borrow().notes.len(), 1);
    // Noted once, and nothing was started again for it.
    f.0.borrow_mut()
        .notes
        .insert("a/own".into(), "2026-01-01T00:00:00Z".into());
    f.runner().keep().unwrap();
    let w = f.0.borrow();
    assert_eq!(w.notes["a/own"], "2026-01-01T00:00:00Z");
    assert_eq!((w.minted, w.secrets["a/own"].as_str()), (0, "KEY=old\n"));
    assert_eq!(w.boxes["daedalus-a.web"].born, born);
}

#[test]
fn a_secret_and_its_note_stay_when_the_app_goes() {
    let f = Fake::new();
    let p = plan(&[("a", locked("a", 'a')), ("b", app("b", 'b'))]);
    run(&f, &p).unwrap();
    let was = f.0.borrow().secrets.clone();
    // Out of the plan, then everything off: the folder stays, and so do they.
    run(&f, &plan(&[("b", app("b", 'b'))])).unwrap();
    f.runner().off().unwrap();
    assert!(f.0.borrow().folders.contains_key(&kept_at("a", "data")));
    assert_eq!(f.0.borrow().notes.len(), 1);
    run(&f, &p).unwrap();
    assert_eq!(f.0.borrow().secrets, was);
    // Both gone, as with the app's data: made as the first time.
    f.0.borrow_mut().secrets.clear();
    f.0.borrow_mut().notes.clear();
    f.runner().keep().unwrap();
    assert_ne!(f.0.borrow().secrets, was);
    assert_eq!((f.0.borrow().minted, f.0.borrow().notes.len()), (2, 1));
}

#[test]
fn a_secret_and_its_note_are_files_of_one_folder() {
    let dir = std::env::temp_dir().join(format!("daedalus-made-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(made_at(&dir, "a", "own"), None);
    // No value, no note.
    assert!(note_made_at(&dir, "a", "own").is_err());
    put_secret_at(&dir, "a", "own", "KEY=x\n").unwrap();
    assert_eq!(made_at(&dir, "a", "own"), None);
    note_made_at(&dir, "a", "own").unwrap();
    let when = made_at(&dir, "a", "own").unwrap();
    assert!(crate::time::day(&when).is_some(), "{when}");
    let of = dir.join("secrets/a");
    let names = std::fs::read_dir(&of).unwrap();
    let mut names: Vec<_> = names.map(|e| e.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, ["own.env", "own.made"]);
    // The value alone gone; then a note nobody can read.
    std::fs::remove_file(of.join("own.env")).unwrap();
    assert_eq!(made_at(&dir, "a", "own"), Some(when));
    std::fs::write(of.join("own.made"), [0xff]).unwrap();
    assert_eq!(made_at(&dir, "a", "own"), Some(String::new()));
    // The app's folder removed takes both.
    std::fs::remove_dir_all(of).unwrap();
    assert_eq!(made_at(&dir, "a", "own"), None);
    std::fs::remove_dir_all(dir).unwrap();
}
