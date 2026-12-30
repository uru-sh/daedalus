//! What the pages of 0.50 and 0.51 look for in some answers. Those pages are
//! files of the phone's and the computer's app, so an app that was not updated
//! asks a newer home with them. Each answer holds these beside today's words.
//!
//! **Goes** with all that is for them (agent/core/src/link/before.rs,
//! `GOES_IN`), the pages' own half (ui/src/lib/before.ts) too.

use super::boards::{arr, items, s, text};
use super::reports::J;
use daedalus_core::link::before;
use serde_json::Value;

/// `holds`: the five things a computer with the settings kept for the others.
pub(super) fn holds(duties: Option<&J>) -> J {
    if !items(duties)
        .iter()
        .any(|d| text(Some(d)).as_deref() == Some("settings"))
    {
        return arr();
    }
    J::Arr(
        ["settings", "sign-in", "database", "door", "builds"]
            .map(s)
            .into(),
    )
}

/// `capabilities`, for these offers.
pub(super) fn capabilities(offers: &J) -> J {
    let offers: Vec<String> = items(Some(offers))
        .iter()
        .filter_map(|o| text(Some(o)))
        .collect();
    J::Arr(before::capabilities(&offers).iter().map(|c| s(c)).collect())
}

/// `roles`, and what each module `provides`, in the answer of `roles.list`.
pub(super) fn who_offers(said: &mut Value) {
    said["roles"] = said["offers"].clone();
    for module in said["modules"].as_object_mut().into_iter().flatten() {
        module.1["provides"] = module.1["offers"].clone();
    }
}

/// `now`, `refused` and `said`: how an app on another computer stands.
pub(super) fn placed(said: &mut Value) {
    let (next, why) = (said["next"].clone(), said["why"]["says"].clone());
    let Some(is) = said["is"].as_str() else {
        return;
    };
    let moves = matches!(is, "coming" | "leaving");
    let now = match is {
        "coming" if next.is_null() => "waiting",
        "coming" => "starting",
        "stuck" if said["data"] == true => "off",
        "stuck" => "refused",
        is => is,
    };
    said["now"] = now.into();
    // Why it waits was said like what it does.
    let waits = moves && !why.is_null();
    said["said"] = if waits { why.clone() } else { next };
    said["refused"] = if moves { Value::Null } else { why };
}

const APPS: &str = "apps";

/// `stands`: how each app of a home without NixOS does.
pub(super) fn own_home(said: &mut Value) {
    for app in said[APPS].as_array_mut().into_iter().flatten() {
        let stands = match app["is"].as_str() {
            Some("off") => "offered",
            Some("runs") => "runs",
            _ => "coming",
        };
        app["stands"] = stands.into();
    }
}

#[cfg(test)]
mod tests {
    use super::super::reports::{parse, stringify};
    use super::*;
    use serde_json::json;

    /// Those pages read the length of the first two without a look, and the
    /// keys of the third.
    #[test]
    fn a_page_of_before_finds_its_words() {
        let words = |text: &str| parse(text).unwrap();
        let held = holds(Some(&words(r#"["settings","sign-in"]"#)));
        assert_eq!(
            stringify(Some(&held)),
            r#"["settings","sign-in","database","door","builds"]"#
        );
        assert_eq!(stringify(Some(&holds(None))), "[]");
        let can = capabilities(&words(r#"["remote-control","awake"]"#));
        assert_eq!(stringify(Some(&can)), r#"["claude.remote_control"]"#);
        let mut said = json!({"offers": {"door": {"provider": "a-door"}},
            "modules": {"a-door": {"offers": ["door"]}}});
        who_offers(&mut said);
        assert_eq!(said["roles"], said["offers"]);
        assert_eq!(said["modules"]["a-door"]["provides"], json!(["door"]));
    }

    #[test]
    fn a_page_of_before_reads_how_an_app_stands() {
        let old = |is: &str, next: Value, why: Value, data: bool| {
            let mut said = json!({"is": is, "next": next, "why": why, "data": data});
            placed(&mut said);
            json!([said["now"], said["said"], said["refused"]])
        };
        let why = || json!({"word": "failed", "says": "No."});
        let none = || Value::Null;
        assert_eq!(
            old("coming", none(), none(), false),
            json!(["waiting", null, null])
        );
        assert_eq!(
            old("coming", none(), why(), false),
            json!(["waiting", "No.", null])
        );
        assert_eq!(
            old("coming", json!("At it"), none(), true),
            json!(["starting", "At it", null])
        );
        assert_eq!(
            old("runs", none(), why(), true),
            json!(["runs", null, "No."])
        );
        assert_eq!(
            old("stuck", none(), why(), false),
            json!(["refused", null, "No."])
        );
        assert_eq!(
            old("stuck", none(), why(), true),
            json!(["off", null, "No."])
        );
        assert_eq!(
            old("leaving", none(), none(), true),
            json!(["leaving", null, null])
        );
        let mut home = json!({(APPS): [{"is": "off"}, {"is": "stuck"}, {"is": "runs"}]});
        own_home(&mut home);
        let stands: Vec<_> = home[APPS]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| &a["stands"])
            .collect();
        assert_eq!(stands, ["offered", "coming", "runs"]);
    }
}
