//! The parts of an app that serve a need it can do without: each waits for the need.

use super::*;

impl Resolver<'_> {
    /// The parts that do not run: what they are for is not met here, nobody gave
    /// a secret they ask for, or no version of them is known to work. Then the
    /// app goes without it.
    pub(super) fn waiting(&self, without: &mut BTreeMap<String, String>) -> Vec<String> {
        let m = self.m;
        let mut away = Vec::new();
        for (name, r) in records(&m["runs"]) {
            let Some(when) = text(&r["when"]) else {
                continue;
            };
            let files = texts(&r["mounts"]);
            let files = files
                .iter()
                .filter_map(|f| m["resources"][f]["text"].as_str());
            let values = records(&r["environment"]).filter_map(|(_, v)| v.as_str());
            let mut asks = values.chain(files).flat_map(names::all);
            let missing = asks.any(|n| {
                matches!(names::read(n), Some(Name::Secret(id)) if !self.secrets.contains_key(id))
            });
            let pin = m["components"][text(&r["component"]).unwrap_or_default()]["pin"].as_str();
            let known = pin.is_some_and(|p| self.here.images.contains_key(p));
            if missing || !known {
                let reason = text(&m["needs"][&when]["reason"]).unwrap_or_default();
                without.entry(when.clone()).or_insert(reason);
            }
            if without.contains_key(&when) {
                away.push(name.clone());
            }
        }
        away
    }

    /// What it offers to assistants, where somebody hands it to one.
    pub(super) fn assistants(&self, away: &[String]) -> Option<Assistants> {
        let a = self.m.get("assistants")?;
        let run = text(&a["run"]).filter(|run| !away.contains(run))?;
        Some(Assistants {
            to: self.offered("assistants")?,
            name: text(&a["name"])?,
            about: text(&a["about"])?,
            port: number(&a["port"])?,
            path: text(&a["path"])?,
            run,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{alone, answer, enter};
    use serde_json::json;

    /// A part that serves an optional need runs where the need is met and what
    /// it asks for was given, in a version that works. Else it is away, with its files, and the app says so.
    #[test]
    fn a_part_for_a_need_waits_for_it() {
        let app = |offered: bool, entered: &[&str], known: bool| {
            let mut s = alone("notes");
            s["modules"]["notes"] = crate::folder::tests::notes_with_tools();
            let images = &mut s["home"]["computers"]["box"]["images"];
            if known {
                images["notes-tools"] = images["notes"].clone();
            }
            enter(&mut s, "notes", entered);
            if offered {
                let hands = json!({"assistants": {"run": "notes", "port": 4000}});
                s["modules"]["gateway"] = crate::folder::tests::notes();
                s["modules"]["gateway"]["id"] = json!("gateway");
                s["modules"]["gateway"]["provides"] = hands;
                s["roles"]["assistants"] = json!("gateway");
            }
            answer(s).unwrap().apps.remove("notes").unwrap()
        };
        let given = &["pass"][..];
        for (offered, entered, known) in [
            (false, given, true),
            (true, &[], true),
            (true, given, false),
        ] {
            let notes = app(offered, entered, known);
            assert_eq!(notes.runs.keys().collect::<Vec<_>>(), ["notes"]);
            assert!(!notes.files.contains_key("words"));
            assert!(notes.assistants.is_none());
            assert_eq!(notes.without["assistants"], "Nobody asks it.");
        }
        let notes = app(true, given, true);
        assert!(notes.runs.contains_key("tools") && notes.files.contains_key("words"));
        assert!(!notes.without.contains_key("assistants"));
        let offer = notes.assistants.unwrap();
        assert_eq!(
            (&*offer.run, offer.port, &*offer.path),
            ("tools", 9000, "/mcp")
        );
        assert_eq!((&*offer.name, &*offer.to), ("Notes", "gateway-notes"));
    }
}
