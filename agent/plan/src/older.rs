//! The plan for a computer whose Daedalus is older. All that is translated is
//! here, and goes when no computer needs it.

use crate::document::{Plan, VERSION};

/// The first Daedalus on a computer that reads version 4.
const READS_4: (u64, u64) = (0, 52);

impl Plan {
    /// The document as a computer with this Daedalus reads it, or why there is
    /// none. One whose version is not known is taken for an old one, which every
    /// newer one reads too.
    pub fn for_daedalus(&self, theirs: Option<&str>) -> Result<serde_json::Value, String> {
        let mut parts = theirs.unwrap_or_default().split('.').map(str::parse);
        let reads_4 = match (parts.next(), parts.next()) {
            (Some(Ok(major)), Some(Ok(minor))) => (major, minor) >= READS_4,
            _ => false,
        };
        let mut plan = self.clone();
        plan.version = VERSION;
        if !reads_4 {
            // It would run the app and leave it the internet.
            let held = |a: &&crate::document::App| a.runs.values().any(|r| r.without_internet);
            if let Some(app) = self.apps.values().find(held) {
                return Err(format!(
                    "{} says it needs no internet, and the Daedalus on {} cannot hold it back yet. Update Daedalus there, then start it again",
                    app.name, self.machine
                ));
            }
            // Theirs is a word it does not know, and nobody there asks for it.
            plan.apps.values_mut().for_each(|a| a.assistants = None);
            plan.version = 3;
        }
        serde_json::to_value(plan).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Assistants, Need};

    /// Computers of 0.50 and 0.51 read version 3.
    #[test]
    fn an_old_computer_gets_the_old_form_and_never_an_app_it_cannot_hold() {
        let mut doc: serde_json::Value =
            serde_json::from_str(include_str!("../../../nix/tests/plan.json")).unwrap();
        doc["version"] = 3.into();
        let mut plan = Plan::read(&doc).unwrap();
        for old in [None, Some("0.50.0"), Some("0.51.7"), Some("dev")] {
            assert_eq!(plan.for_daedalus(old).unwrap(), doc, "{old:?}");
        }
        let mut offers = plan.clone();
        offers.apps.values_mut().next().unwrap().assistants = Some(Assistants {
            name: "Notes".into(),
            about: "What is written.".into(),
            run: "notes".into(),
            port: 8080,
            path: "/mcp".into(),
            to: "gateway".into(),
        });
        assert_eq!(offers.for_daedalus(Some("0.51.0")).unwrap(), doc);
        doc["version"] = 4.into();
        for new in ["0.52.0", "1.0.0"] {
            assert_eq!(plan.for_daedalus(Some(new)).unwrap(), doc, "{new}");
        }

        let app = plan.apps.values_mut().next().unwrap();
        app.runs.values_mut().next().unwrap().without_internet = true;
        let says = format!("{} says it needs no internet", app.name);
        let new = plan.for_daedalus(Some("0.52.0")).unwrap();
        assert_eq!(Plan::read(&new).unwrap().apps, plan.apps);
        let why = plan.for_daedalus(Some("0.51.0")).unwrap_err();
        assert!(why.starts_with(&says), "{why}");
        let needs = plan.needs();
        assert!(needs
            .iter()
            .any(|(at, n)| *n == Need::WithoutInternet && at.ends_with("withoutInternet")));
    }
}
