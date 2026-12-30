//! How the first apps of a server without a domain stand, by their switches.

use super::*;

/// Some modules, as the first page of a server without a domain needs them.
#[derive(Default)]
pub(in crate::service::web) struct FirstApps {
    /// On in what runs.
    pub runs: BTreeSet<String>,
    /// Switched on, whether that is applied or not.
    pub wanted: BTreeSet<String>,
    /// Of those, the ones no Apply has written yet.
    pub waiting: BTreeSet<String>,
    /// Whether an Apply would carry anything else.
    pub others: bool,
    /// The settings of each, as they will be and as an Apply wrote them.
    pub settings: Value,
    pub applied: Value,
}
pub(in crate::service::web) async fn first_apps(
    ctx: &Context,
    ids: &[&str],
) -> Result<FirstApps, OpError> {
    let r = read(ctx).await?;
    // The switches are looked at one by one below: a pick is one of them.
    let ours = ["modules.enabled", "modules.answers"];
    let others = r.edit.changes.iter().any(|f| !ours.contains(f));
    let answers = &r.edit.desired["modules"]["answers"];
    Ok(stand(r.all(), (&r.moved.0, answers), others, ids))
}
pub(super) fn stand(
    all: Vec<Switch>,
    (modules, answers): (&Value, &Value),
    others: bool,
    ids: &[&str],
) -> FirstApps {
    let written = |id: &str| modules["modules"][id]["enabled"] == true;
    let mut found = FirstApps {
        others,
        settings: Value::Object(Map::new()),
        applied: Value::Object(Map::new()),
        ..FirstApps::default()
    };
    for m in all {
        let (applied, next) = settings(modules, answers, &m.id);
        let answered = next != applied;
        if !ids.contains(&m.id.as_str()) {
            // One that no Apply wrote yet stands as it runs.
            let stands = modules["modules"][&m.id]["enabled"].as_bool();
            found.others |= m.switched && m.desired != stands.unwrap_or(m.running);
            found.others |= answered;
            continue;
        }
        found.settings[&m.id] = next;
        found.applied[&m.id] = applied;
        if m.running {
            found.runs.insert(m.id.clone());
        }
        if m.desired && (answered || !written(&m.id)) {
            found.waiting.insert(m.id.clone());
        }
        if m.desired || written(&m.id) {
            found.wanted.insert(m.id);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::Exports;
    use super::*;
    use serde_json::json;

    /// Another answer waits as a pick does, until it is what was applied; and
    /// one of an app that is not asked for here is somebody's other change.
    #[test]
    fn another_answer_waits_until_it_is_applied() {
        let ex = Exports {
            running: BTreeMap::from(["pictures", "other"].map(|id| (id.to_owned(), true))),
            ..Exports::default()
        };
        let look = |id: &str, applied: bool| {
            let desired = json!({"enabled": {}, "answers": {id: {"find": false}}});
            let is = json!({"enabled": true, "settings": {"find": applied}});
            let modules = json!({"modules": {"pictures": is}});
            let site = json!({ "modules": &desired });
            let all = switches(&ex, &site, &(modules.clone(), json!({})), "example.test");
            stand(all, (&modules, &desired["answers"]), false, &["pictures"])
        };
        let asked = look("pictures", true);
        assert!(asked.waiting.contains("pictures") && !asked.others);
        assert_eq!(asked.settings["pictures"]["find"], false);
        assert_eq!(asked.applied["pictures"]["find"], true);
        let done = look("pictures", false);
        assert!(done.waiting.is_empty() && !done.others);
        assert!(look("other", true).others);
    }
}
