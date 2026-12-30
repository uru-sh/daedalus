//! What the pages of 0.50 and 0.51 look for in three answers. Those pages are
//! files of the phone's and the computer's app, so an app that was not updated
//! asks a newer home with them. Each answer holds these beside today's words.
//!
//! **Goes** with agent/core/src/link/before.rs, and with the pages' own half
//! (ui/src/lib/before.ts).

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
}
