//! The parts of an app it can do without: each waits for a need, or for a yes.

use super::*;

impl Resolver<'_> {
    /// The parts that do not run: what they are for is not met here, nobody gave
    /// a secret they ask for, or no version of them is known to work. Then the
    /// app goes without it. One that waits for a yes is away only for a no; with
    /// a yes it is a part like any other, and what it lacks is refused.
    pub(super) fn waiting(&mut self, without: &mut BTreeMap<String, String>) -> Vec<String> {
        let m = self.m;
        let mut away = Vec::new();
        for (name, r) in records(&m["runs"]) {
            let Some(when) = text(&r["when"]) else {
                continue;
            };
            if m["settings"].get(&when).is_some() {
                if self.setting(&when) != true {
                    away.push(name.clone());
                }
                continue;
            }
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
    use crate::resolve::{resolve, Input};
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
                s["modules"]["gateway"]["offers"] = hands;
                s["offers"]["assistants"] = json!("gateway");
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

    /// A part behind a question runs while the answer is yes. A no takes the
    /// part and its files away, and leaves its folder where it is.
    #[test]
    fn a_part_for_a_yes_goes_with_a_no() {
        let app = |answered: Option<bool>, known: bool| {
            let mut s = alone("notes");
            s["modules"]["notes"] = crate::folder::tests::pictures();
            let images = &mut s["home"]["computers"]["box"]["images"];
            images["pictures"] = images["notes"].clone();
            if known {
                images["pictures-find"] = images["notes"].clone();
            }
            s["modules"]["notes"]["id"] = json!("notes");
            let mut input: Input = serde_json::from_value(s).unwrap();
            if let Some(yes) = answered {
                let notes = input.apps.get_mut("notes").unwrap();
                notes.settings.insert("find".into(), json!(yes));
            }
            resolve(&input).map(|mut plan| plan.apps.remove("notes").unwrap())
        };
        for yes in [None, Some(true)] {
            let on = app(yes, true).unwrap();
            assert!(on.runs.contains_key("find") && on.files.contains_key("words"));
            assert_eq!(on.runs["pictures"].depends_on, ["find"]);
        }
        // Off, no version of it is asked for either.
        for known in [true, false] {
            let off = app(Some(false), known).unwrap();
            assert_eq!(off.runs.keys().collect::<Vec<_>>(), ["pictures"]);
            assert!(off.runs["pictures"].depends_on.is_empty());
            assert!(off.folders.contains_key("found") && !off.files.contains_key("words"));
            assert!(!off.without.contains_key("find"));
        }
        // It was wanted, so that it cannot run is said.
        let why = app(None, false).unwrap_err();
        assert!(why.len() == 1 && why[0].contains("runs.find"), "{why:?}");
        assert!(app(None, true).is_ok());
    }
}
