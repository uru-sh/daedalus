//! What a person says yes or no to when an app is put on a computer: the
//! settings of the app that are answered so, each with the memory a yes costs.
//!
//! A part with `when` on such a setting is there only while the answer is yes
//! (agent/plan `waiting.rs`). An answer nobody gave is the app's own.
//!
//! **A yes that does not fit is never given silently**: the question says why
//! and stands at no.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};

/// By the setting's ID.
pub type Answers = BTreeMap<String, bool>;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    /// In the app's own words.
    pub label: String,
    /// What it is now, or what the app itself says.
    pub yes: bool,
    /// What a yes takes, in MB; 0 when it runs nothing more.
    #[cfg_attr(test, ts(type = "number"))]
    pub memory: u64,
    /// In MB; 0 where it is not known.
    #[cfg_attr(test, ts(type = "number"))]
    pub download: u64,
    /// Why a yes is not possible here now.
    pub why: Option<String>,
}

/// The settings of an app as its manifest has them.
#[derive(Clone, Copy)]
pub struct Asked<'a>(pub &'a Value);

impl<'a> Asked<'a> {
    fn all(self) -> impl Iterator<Item = (&'a String, &'a Value)> {
        let all = self.0["settings"].as_object().into_iter().flatten();
        // Not a switch of ours that each computer has.
        all.filter(|(_, s)| s["type"] == "boolean" && s["scope"] != "machine")
    }

    /// The question a part waits for a yes to.
    pub fn of(self, run: &str) -> Option<&'a str> {
        let when = self.0["runs"][run]["when"].as_str()?;
        self.all().any(|(id, _)| id == when).then_some(when)
    }

    fn runs(self) -> impl Iterator<Item = (&'a String, &'a Value)> {
        self.0["runs"].as_object().into_iter().flatten()
    }

    /// A no to each: what the app cannot do without is left.
    pub fn none(self) -> Answers {
        self.all().map(|(id, _)| (id.clone(), false)).collect()
    }

    /// Each question with what was said, else what the app says itself.
    pub fn whole(self, said: impl Fn(&str) -> Option<bool>) -> Answers {
        let own = |s: &Value| s["default"] == true;
        self.all()
            .map(|(id, s)| (id.clone(), said(id).unwrap_or(own(s))))
            .collect()
    }

    pub fn in_settings(self, settings: &Value) -> Answers {
        self.whole(|id| settings[id].as_bool())
    }

    /// Whether this part is there with these answers.
    pub fn runs_with(self, run: &str, answers: &Answers) -> bool {
        self.of(run).is_none_or(|q| answers.get(q) == Some(&true))
    }

    /// Bytes, of the parts that are there with these answers.
    pub fn memory(self, answers: &Answers) -> u64 {
        let of = |r: &Value| r["limits"]["memoryMb"].as_u64().unwrap_or(0);
        let there = self.runs().filter(|(run, _)| self.runs_with(run, answers));
        there.map(|(_, r)| of(r) << 20).sum()
    }

    /// What is asked where the answers are `now`. `not` says why some answers
    /// are not possible here; each yes is looked at beside the ones before it,
    /// so all that stand at yes fit together.
    pub fn ask(self, now: &Answers, not: impl Fn(&Answers) -> Option<String>) -> Vec<Question> {
        let mut fits = self.none();
        let least = self.memory(&fits);
        self.all()
            .map(|(id, s)| {
                let with = |to: &Answers| {
                    let mut to = to.clone();
                    to.insert(id.clone(), true);
                    to
                };
                let runs = self.runs().any(|(run, _)| self.of(run) == Some(id));
                let why = runs.then(|| not(&with(&fits))).flatten();
                let yes = why.is_none() && now.get(id) == Some(&true);
                let question = Question {
                    id: id.clone(),
                    label: s["label"].as_str().unwrap_or(id).to_owned(),
                    yes,
                    memory: (self.memory(&with(&self.none())) - least) >> 20,
                    download: 0,
                    why,
                };
                if yes {
                    fits = with(&fits);
                }
                question
            })
            .collect()
    }

    /// What was said that this app does not ask.
    pub fn unknown(self, answers: &Answers) -> Option<&str> {
        let asks = |id: &str| self.all().any(|(q, _)| q == id);
        let mut said = answers.keys().map(String::as_str);
        said.find(|id| !asks(id))
    }
}

/// `settings` with these answers in it.
pub fn said(settings: &Map<String, Value>, answers: &Answers) -> Map<String, Value> {
    let answers = answers.iter().map(|(id, yes)| (id.clone(), (*yes).into()));
    settings.clone().into_iter().chain(answers).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn app() -> Value {
        json!({
            "settings": {
                "find": {"type": "boolean", "default": true, "label": "Find people"},
                "maps": {"type": "boolean", "default": true, "label": "Maps"},
                "here": {"type": "boolean", "default": true, "scope": "machine"},
                "short": {"type": "boolean", "default": false, "label": "Short names"},
                "language": {"type": "string", "default": "en"},
            },
            "runs": {
                "app": {"limits": {"memoryMb": 500}},
                "find": {"when": "find", "limits": {"memoryMb": 2000}},
                "maps": {"when": "maps", "limits": {"memoryMb": 1000}},
                "tools": {"when": "assistants"},
            },
        })
    }

    #[test]
    fn each_yes_says_what_it_costs_and_what_does_not_fit_stands_at_no() {
        let app = app();
        let asked = Asked(&app);
        let now = asked.whole(|_| None);
        let room = |mb: u64| {
            let not = |a: &Answers| (asked.memory(a) > mb << 20).then(|| "No.".to_string());
            let all = asked.ask(&now, not).into_iter();
            all.map(|q| (q.id, q.yes, q.memory, q.why.is_some()))
                .collect::<Vec<_>>()
        };
        let is = |id: &str, yes, memory, no| (id.to_string(), yes, memory, no);
        let short = [is("short", false, 0, false)];
        let all = [is("find", true, 2000, false), is("maps", true, 1000, false)];
        assert_eq!(room(3500), [&all[..], &short].concat());
        // Beside the first the second has no room.
        let one = [is("find", true, 2000, false), is("maps", false, 1000, true)];
        assert_eq!(room(3000), [&one[..], &short].concat());
        let other = [is("find", false, 2000, true), is("maps", true, 1000, false)];
        assert_eq!(room(1500), [&other[..], &short].concat());
    }

    #[test]
    fn a_part_for_a_need_is_no_question() {
        let app = app();
        let asked = Asked(&app);
        assert_eq!((asked.of("tools"), asked.of("app")), (None, None));
        assert!(asked.runs_with("tools", &asked.none()));
        assert!(!asked.runs_with("find", &asked.none()));
        let said = Answers::from([("language".into(), true)]);
        assert_eq!(asked.unknown(&said), Some("language"));
    }
}
