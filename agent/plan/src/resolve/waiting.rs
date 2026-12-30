//! The parts of an app it can do without: each waits for a need, or for a yes.

use super::*;
use std::collections::BTreeSet;

/// The secrets that the values and the files of a part name.
fn named<'a>(m: &'a Value, files: &'a BTreeMap<String, String>, run: &'a Value) -> Vec<&'a str> {
    let mounts = run["mounts"].as_array().into_iter().flatten();
    let texts = mounts.filter_map(|f| {
        let r = &m["resources"][f.as_str()?];
        let asset = || Some(files.get(r["asset"].as_str()?)?.as_str());
        r["text"].as_str().or_else(asset)
    });
    let values = records(&run["environment"]).filter_map(|(_, v)| v.as_str());
    let asks = values.chain(texts).flat_map(names::all);
    asks.filter_map(|n| match names::read(n) {
        Some(Name::Secret(id)) => Some(id),
        _ => None,
    })
    .collect()
}

/// The settings that a secret of the manifest `m` hangs on: with a no to each of
/// them nothing asks for it. None when the app asks for it either way. `files`
/// are the texts of the app's own files.
pub fn questions_of(m: &Value, files: &BTreeMap<String, String>, secret: &str) -> Vec<String> {
    let mut services = records(&m["calls"]["services"]);
    if services.any(|(_, s)| s["secret"] == secret) {
        return Vec::new();
    }
    let asks = |r: &Value| {
        texts(&r["secrets"]).iter().any(|s| s == secret) || named(m, files, r).contains(&secret)
    };
    let runs = records(&m["runs"]).filter(|(_, r)| asks(r));
    let when = |r: &Value| text(&r["when"]).filter(|w| m["settings"].get(w).is_some());
    let all: Option<BTreeSet<_>> = runs.map(|(_, r)| when(r)).collect();
    all.into_iter().flatten().collect()
}

impl Resolver<'_> {
    /// The parts that somebody said no to.
    pub(super) fn off(&mut self) -> Vec<String> {
        let mut off = Vec::new();
        for (name, r) in records(&self.m["runs"]) {
            let when = text(&r["when"]).filter(|w| self.m["settings"].get(w).is_some());
            if when.is_some_and(|w| self.setting(&w) != true) {
                off.push(name.clone());
            }
        }
        off
    }

    /// Whether only parts that somebody said no to ask for this secret.
    pub(super) fn behind_a_no(&mut self, secret: &str) -> bool {
        let all = questions_of(self.m, &self.choices.files, secret);
        !all.is_empty() && all.iter().all(|q| self.setting(q) != true)
    }

    /// What a part starts after. For one that is away, what that one starts
    /// after itself.
    pub(super) fn starts_after(&self, asked: &[String], away: &[String]) -> Vec<String> {
        let (mut after, mut seen) = (Vec::new(), BTreeSet::new());
        let mut next: Vec<String> = asked.iter().rev().cloned().collect();
        while let Some(one) = next.pop() {
            if !seen.insert(one.clone()) {
                continue;
            }
            match away.contains(&one) {
                true => next.extend(texts(&self.m["runs"][&one]["dependsOn"])),
                false => after.push(one),
            }
        }
        after
    }

    /// The parts that do not run: those that are `off`, and those for a need that
    /// is not met here, that nobody gave a secret they ask for, or of which no
    /// version is known to work. Then the app goes without it. One that somebody
    /// said yes to is a part like any other, and what it lacks is refused.
    pub(super) fn waiting(
        &self,
        off: Vec<String>,
        without: &mut BTreeMap<String, String>,
    ) -> Vec<String> {
        let m = self.m;
        let mut away = off;
        for (name, r) in records(&m["runs"]) {
            let when = text(&r["when"]).filter(|w| m["settings"].get(w).is_none());
            let Some(when) = when else {
                continue;
            };
            let mut asks = named(m, &self.choices.files, r).into_iter();
            let missing = asks.any(|id| !self.secrets.contains_key(id));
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
    use crate::document::App;
    use crate::resolve::{resolve, Input};
    use serde_json::{json, Value};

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

    /// `pictures` behind the answer `yes`, with what `more` makes of its manifest.
    fn asked(yes: bool, more: impl FnOnce(&mut Value)) -> Result<App, Vec<String>> {
        let mut s = alone("notes");
        let mut m = crate::folder::tests::pictures();
        m["id"] = json!("notes");
        more(&mut m);
        s["modules"]["notes"] = m;
        let images = &mut s["home"]["computers"]["box"]["images"];
        for pin in ["pictures", "pictures-find"] {
            images[pin] = images["notes"].clone();
        }
        let mut input: Input = serde_json::from_value(s).unwrap();
        let notes = input.apps.get_mut("notes").unwrap();
        notes.settings.insert("find".into(), json!(yes));
        let words = "key=@secret.key@".to_string();
        notes.files.insert("files/words".into(), words);
        resolve(&input).map(|mut plan| plan.apps.remove("notes").unwrap())
    }

    /// A key that only a part behind a no asks for is not demanded; one that the
    /// rest asks for too is.
    #[test]
    fn a_secret_of_a_part_that_is_off_is_not_demanded() {
        let key = |m: &mut Value| {
            m["secrets"] = json!({"key": {"source": "entered", "variable": "KEY"}});
        };
        let ways: [fn(&mut Value); 3] = [
            |m| m["runs"]["find"]["environment"] = json!({"KEY": "@secret.key@"}),
            |m| m["runs"]["find"]["secrets"] = json!(["key"]),
            |m| {
                let target = json!({"asset": "files/words", "target": "/words"});
                m["resources"]["key"] = target;
                let mounts = m["runs"]["find"]["mounts"].as_array_mut();
                mounts.unwrap().push(json!("key"));
            },
        ];
        for way in ways {
            let of = |yes: bool, main: bool| {
                asked(yes, |m| {
                    key(m);
                    way(m);
                    if main {
                        m["runs"]["pictures"]["environment"]["KEY"] = json!("@secret.key@");
                    }
                })
            };
            let off = of(false, false).unwrap();
            assert!(!off.runs.contains_key("find") && off.secrets.is_empty());
            for (yes, main) in [(true, false), (true, true), (false, true)] {
                let why = of(yes, main).unwrap_err();
                assert!(why[0].contains("the secret key is missing"), "{why:?}");
            }
        }
    }

    /// The order stays through a part that is off.
    #[test]
    fn a_part_starts_after_what_the_one_that_is_off_starts_after() {
        let of = |yes| {
            let app = asked(yes, |m| {
                m["runs"]["store"] = m["runs"]["pictures"].clone();
                m["runs"]["store"]
                    .as_object_mut()
                    .unwrap()
                    .remove("dependsOn");
                m["runs"]["find"]["dependsOn"] = json!(["store"]);
            });
            app.unwrap().runs["pictures"].depends_on.clone()
        };
        assert_eq!(of(true), ["find"]);
        assert_eq!(of(false), ["store"]);
    }
}
