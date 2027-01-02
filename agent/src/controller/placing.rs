//! Which apps of the catalog can run on another computer of the home, and the
//! plan that makes one run there (Daedalus 1.0 card 11.6).
//!
//! There is no list of names. The host exports what each app's own files say
//! (nix/platform/placing.nix), the resolver makes the plan it makes for the
//! server (daedalus_plan), and what cannot be a plan for a computer without
//! NixOS and without this home's other apps is said in words here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use daedalus_folders::offers;
use daedalus_pins::List;
use daedalus_plan::document::{Filled, Need, Plan};
use daedalus_plan::resolve::{never_keyed, questions_of, resolve, Choices, Input};
use daedalus_plan::rows::{self, Home, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::controller::address::Opened;
use crate::controller::folders::folders;
use crate::controller::questions::{said, Answers, Asked};
use crate::node::containers::tested;

/// The export, as the host writes it.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Placing {
    /// The server.
    pub computer: String,
    timezone: String,
    images: BTreeMap<String, String>,
    #[serde(default)]
    domains: BTreeMap<String, Option<String>>,
    /// The home itself answers for its models (controller/home/models.rs), so
    /// an app that asks them runs anywhere. A server's are asked at LiteLLM.
    #[serde(default)]
    pub models: bool,
    pub apps: BTreeMap<String, Entry>,
    /// The versions of the home's own folders, which no list has.
    #[serde(skip, default = "own")]
    own: Option<Arc<List>>,
}

fn own() -> Option<Arc<List>> {
    Some(Arc::clone(&folders().versions))
}

#[derive(Clone, Debug, Deserialize)]
pub struct Entry {
    manifest: Value,
    /// On at the server.
    pub enabled: bool,
    /// Where its data would be at the server.
    pub folders: Vec<PathBuf>,
    /// Only an app that is data alone has these two.
    settings: Option<Map<String, Value>>,
    #[serde(default)]
    files: BTreeMap<String, String>,
}

/// Something a person enters for the app.
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "PlaceAsks"))]
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asks {
    pub id: String,
    /// The one line that is meant; none when it is a file of several.
    pub variable: Option<String>,
    pub required: bool,
    /// The settings it hangs on: with a no to each of them nothing asks for it.
    /// None: it is asked for either way.
    pub questions: Vec<String>,
    /// What to do for it, and where, as the app's setup says.
    pub text: Option<String>,
    pub url: Option<String>,
}

impl Asks {
    /// Whether the app does not start without it, with these answers.
    pub fn needed(&self, answers: &Answers) -> bool {
        let mut on = self.questions.iter();
        self.required && (self.questions.is_empty() || on.any(|q| answers.get(q) == Some(&true)))
    }
}

/// What it needs of NixOS, for the words a manifest has for it.
const NIXOS: [(&str, &str); 9] = [
    ("devices", "what is plugged into it"),
    ("hostNetwork", "the whole network of its computer"),
    ("game", "a port open to the internet"),
    ("namespace", "a network of its own"),
    ("database", "a database it shares with other apps"),
    ("gateway", "the models your apps share"),
    ("storage", "folders it shares with other apps"),
    ("build", "a program that is built there"),
    ("jobs", "jobs at set times"),
];

fn list(of: &[&str]) -> String {
    match of {
        [] => String::new(),
        [one] => (*one).into(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

fn records(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}

impl Entry {
    pub fn name(&self) -> &str {
        self.manifest["name"].as_str().unwrap_or_default()
    }
    /// Whether it may be open to whoever brings its key from the internet.
    pub fn opens_by_a_key(&self) -> bool {
        never_keyed(&self.manifest).is_none()
    }
    /// It runs only on the computers of the person it belongs to.
    pub fn private(&self) -> bool {
        self.manifest["private"] == true
    }

    /// The settings that are answered with yes or no.
    pub fn asked(&self) -> Asked<'_> {
        Asked(&self.manifest)
    }

    /// The answers with what a person said, else what the server has for it.
    pub fn answers(&self, given: &Answers) -> Answers {
        let here = |id: &str| self.settings.as_ref()?.get(id)?.as_bool();
        self.asked()
            .whole(|id| given.get(id).copied().or_else(|| here(id)))
    }

    /// Its parts, by name.
    pub fn parts(&self) -> Vec<String> {
        records(&self.manifest["runs"])
            .map(|(part, _)| part.clone())
            .collect()
    }

    /// What a person enters for it.
    pub fn asks(&self) -> Vec<Asks> {
        let m = &self.manifest;
        let entered = records(&m["secrets"]).filter(|(_, s)| s["source"] == "entered");
        entered
            .map(|(id, s)| {
                let slot = format!("{id}.sops");
                let steps = m["setup"].as_array().into_iter().flatten();
                let step = steps.into_iter().find(|t| t["slot"] == *slot);
                let word = |k: &str| step.and_then(|t| t[k].as_str()).map(str::to_owned);
                Asks {
                    id: id.clone(),
                    variable: s["variable"].as_str().map(str::to_owned),
                    required: s["required"] != false,
                    questions: questions_of(m, &self.files, id),
                    text: word("text"),
                    url: word("url"),
                }
            })
            .collect()
    }

    /// Why it runs on the server alone, in its own files' words.
    fn only_there(&self, server: &str, models: bool) -> Vec<String> {
        let m = &self.manifest;
        let mut why = Vec::new();
        let mut say = |line: String| {
            if !why.contains(&line) {
                why.push(line);
            }
        };
        if m.get("native").is_some() || m.get("agent").is_some() || self.settings.is_none() {
            let asked = &m["native"]["requires"];
            let words: Vec<&str> = NIXOS
                .iter()
                .filter(|(key, _)| asked.get(key).is_some())
                .map(|(_, words)| *words)
                .collect();
            say(match &words[..] {
                [] => "It needs NixOS.".into(),
                some => format!("It needs NixOS, for {}.", list(some)),
            });
            return why;
        }
        for (_, n) in records(&m["needs"]).filter(|(_, n)| n["missing"] == "block") {
            match n["offer"].as_str() {
                // It opens on its own computer, and the gate there is Daedalus.
                Some(offers::DOOR | "sign-in") => {}
                Some(offers::MODELS) if models => {}
                Some("database") => say(format!(
                    "It keeps its data in the database of {server}, with other apps."
                )),
                Some("mail") => say(format!("It has to send mail, and only {server} can.")),
                _ => say(format!(
                    "It works with other apps, and those are on {server}."
                )),
            }
        }
        if records(&m["resources"]).any(|(_, r)| r.get("owner").is_some()) {
            say(format!(
                "It uses folders of other apps, and those are on {server}."
            ));
        }
        if records(&m["components"]).any(|(_, c)| c.get("pin").is_none()) {
            say(format!(
                "{server} builds it, and has no copy for another computer."
            ));
        }
        why
    }
}

/// What the runner of a computer cannot do, in words.
fn unsupported(need: Need, server: &str) -> String {
    match need {
        Need::Clients
        | Need::SignedInAs
        | Need::Isolated
        | Need::HealthKey
        | Need::WaitsForSignIn
        | Need::Public => {
            format!("It has to be told who opens it, and only {server} can tell it yet.")
        }
        _ => format!("It works with other apps, and those are on {server}."),
    }
}

/// What of `plan` a computer without NixOS does not do.
pub(crate) fn cannot_carry(plan: &Plan, server: &str) -> Vec<String> {
    let cannot = plan.needs().into_iter().map(|(_, need)| need);
    let cannot = cannot.filter(|need| !crate::node::containers::carries(*need));
    let mut why: Vec<String> = cannot.map(|need| unsupported(need, server)).collect();
    why.dedup();
    why
}

impl Placing {
    /// The plan with this app alone, for a computer called `on`; or every
    /// reason there is none. `processor` is that computer's, where it is known;
    /// `entered` are the values it has or gets, `answers` what a person said.
    pub fn plan(
        &self,
        id: &str,
        on: &str,
        processor: Option<&str>,
        entered: &[String],
        answers: &Answers,
    ) -> Result<Plan, Vec<String>> {
        self.plan_at(id, on, processor, entered, answers, None)
    }

    /// The same, with the address it has on the internet: open to whoever brings
    /// its key, by this computer's own tunnel.
    pub fn plan_at(
        &self,
        id: &str,
        on: &str,
        processor: Option<&str>,
        entered: &[String],
        answers: &Answers,
        address: Option<&Opened>,
    ) -> Result<Plan, Vec<String>> {
        let Some(app) = self.apps.get(id) else {
            return Err(vec!["The catalog has no such app.".into()]);
        };
        let server = &self.computer;
        let why = app.only_there(server, self.models);
        if !why.is_empty() {
            return Err(why);
        }
        let computer = |c: &str| rows::Computer {
            timezone: self.timezone.clone(),
            images: self.images.clone(),
            front: c == on,
            models: self.models,
        };
        let at = |home: &str| Row {
            home: home.into(),
            number: 1,
        };
        let input = Input {
            machine: on.into(),
            home: Home {
                computers: [server.as_str(), on]
                    .map(|c| (c.to_string(), computer(c)))
                    .into(),
                domains: (self.domains.clone().into_iter())
                    .chain(address.map(|a| (a.domain.clone(), None)))
                    .collect(),
                addresses: (address.iter())
                    .map(|a| (a.name.clone(), a.leads(id, on)))
                    .collect(),
                homes: [
                    (rows::app(id, rows::main_part(&app.manifest)), at(on)),
                    (rows::SIGN_IN.to_string(), at(server)),
                ]
                .into_iter()
                .chain(address.map(|_| (rows::door(on), at(on))))
                .collect(),
                mail: None,
            },
            modules: [(id.to_string(), app.manifest.clone())].into(),
            // What does something for other apps is at the server.
            offers: BTreeMap::new(),
            apps: [(
                id.to_string(),
                Choices {
                    settings: said(&app.settings.clone().unwrap_or_default(), answers),
                    entered: entered.to_vec(),
                    who: Some(Opened::who(address)),
                    files: app.files.clone(),
                    ..Default::default()
                },
            )]
            .into(),
        };
        let mut plan = resolve(&input).map_err(|all| {
            tracing::info!(app = id, why = all.join("; "), "placing: no plan");
            let said = all.into_iter().map(|line| {
                if line.contains("no image is pinned") {
                    return format!("{server} has not chosen a version of it yet.");
                }
                let line = line.strip_prefix(&format!("{id}: ")).unwrap_or(&line);
                format!("It has no plan: {line}.")
            });
            said.collect::<Vec<_>>()
        })?;
        let why = cannot_carry(&plan, server);
        if !why.is_empty() {
            return Err(why);
        }
        let lists = self.lists();
        let lists: Vec<&List> = lists.iter().map(|l| &**l).collect();
        // The app's own files travel in the plan.
        for (app, entry) in &mut plan.apps {
            if let Some(processor) = processor {
                for run in entry.runs.values_mut() {
                    run.image = tested::on(&lists, &run.image, processor).ok_or_else(|| {
                        vec![format!("{}.", tested::no_build(&entry.name, processor))]
                    })?;
                }
            }
            for file in entry.files.values_mut() {
                if let Some(asset) = file.asset.take() {
                    let text = self.apps[app].files.get(&asset);
                    file.text = Some(Filled::Text(text.cloned().unwrap_or_default()));
                }
            }
        }
        Ok(plan)
    }

    fn lists(&self) -> Vec<Arc<List>> {
        use crate::node::tested::{built_in, list};
        let lists = [list(), built_in()].into_iter();
        lists.chain(self.own.clone()).collect()
    }

    /// The bytes that what `plan` runs is downloaded in, of those a list knows.
    pub fn download(&self, plan: &Plan) -> u64 {
        let lists = self.lists();
        let lists: Vec<&List> = lists.iter().map(|l| &**l).collect();
        let runs = plan.apps.values().flat_map(|a| a.runs.values());
        let images: BTreeSet<&str> = runs.map(|r| r.image.as_str()).collect();
        let sizes = images.iter().filter_map(|i| tested::size(&lists, i));
        sizes.sum()
    }

    /// Why no other computer can run it, with a no to each question; none when
    /// one can.
    pub fn cannot(&self, id: &str) -> Vec<String> {
        let asks = self.apps.get(id).map(Entry::asks).unwrap_or_default();
        let all: Vec<String> = asks.into_iter().map(|a| a.id).collect();
        let none = self.apps.get(id).map(|a| a.asked().none());
        self.plan(
            id,
            "another-computer",
            None,
            &all,
            &none.unwrap_or_default(),
        )
        .err()
        .unwrap_or_default()
    }

    /// Something of the app is at the server: it is on, or a folder of its
    /// data is there. One that cannot be looked into counts.
    pub fn at_the_server(&self, id: &str) -> Option<There> {
        let app = self.apps.get(id)?;
        if app.enabled {
            return Some(There::On);
        }
        let holds = |dir: &PathBuf| match std::fs::read_dir(dir) {
            Ok(mut inside) => inside.next().is_some(),
            Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        };
        app.folders.iter().any(holds).then_some(There::Data)
    }

    /// Why the app can be put on no other computer, in a person's words.
    pub fn stays(&self, id: &str) -> Option<String> {
        let (name, server) = (self.apps.get(id)?.name(), &self.computer);
        let what = match self.at_the_server(id)? {
            There::On => format!("{name} is on {server}, and so is its data."),
            There::Data => format!("The data of {name} is on {server}."),
        };
        Some(format!(
            "{what} It stays there: Daedalus cannot move it yet."
        ))
    }
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AtTheServer"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum There {
    On,
    Data,
}

#[cfg(test)]
pub(crate) mod tests;
