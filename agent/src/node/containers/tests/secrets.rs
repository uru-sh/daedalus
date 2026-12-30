//! What becomes of a secret that was made here when its app is another.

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
