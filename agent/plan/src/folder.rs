//! An app's folder in the words the resolver reads. The contract's words
//! (agent/folders) are the ones an app is written in; what a machine runs is
//! still made from one kind of manifest, by one resolver, until the last
//! folder is converted and the old words go (17.10). A word no machine can
//! carry out yet is said, never dropped.

use crate::manifest;
use daedalus_folders::app::{part_name, Address, App, News, SignIn};
use daedalus_folders::home::not_drawn;
use daedalus_folders::names::{self, parts, Part};
use daedalus_folders::versions::Thing;
use daedalus_folders::{needs, Entry, From, Index, Root};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// The setting that says who may open an app behind the home's sign-in. It is
/// the home's choice and the same for every app, so no folder has it.
pub const WHO: &str = "authGroups";

/// Who does what a need asks for, as the manifests of today call it. A job of
/// `needs::OFFERS` that is not here is one of `needs::LATER`.
const ROLES: [(&str, &str); 5] = [
    ("database", "database"),
    ("mail", "mail"),
    ("models", "ai-gateway"),
    ("sign-in", "sign-in"),
    ("metrics", "monitoring"),
];

fn is_later(offer: &str) -> bool {
    needs::LATER.contains(&offer)
}

/// The manifests of the apps that are whole, by ID. One that cannot run yet
/// moves to the problems.
pub fn manifests(index: &mut Index) -> BTreeMap<String, Value> {
    let mut all = BTreeMap::new();
    let mut not_yet = Vec::new();
    for (id, entry) in &index.apps {
        match manifest_of(entry) {
            Ok(m) => {
                all.insert(id.clone(), m);
            }
            Err(why) => not_yet.push((id.clone(), why)),
        }
    }
    for (id, why) in not_yet {
        if let Some(entry) = index.apps.remove(&id) {
            index.say(entry.from, &entry.folder, why);
        }
    }
    all
}

/// One folder, for the person who writes it: the same reader as a home's, and
/// the same sentences. Right, and what is still worth saying; or what is wrong.
pub fn check(dir: &std::path::Path) -> Result<Vec<String>, Vec<String>> {
    if !dir.is_dir() {
        return Err(vec![format!("{} is no folder", dir.display())]);
    }
    let says = told(Root::of(From::Own, dir).walk())?;
    match says.is_empty() {
        true => Err(vec![format!("{} has no app.json", dir.display())]),
        false => Ok(says),
    }
}

fn told(mut index: Index) -> Result<Vec<String>, Vec<String>> {
    manifests(&mut index);
    if !index.problems.is_empty() {
        return Err(index.problems.into_iter().map(|p| p.says).collect());
    }
    let apps = index.apps.values();
    let mut says: Vec<_> = apps
        .clone()
        .map(|e| format!("{} is right", e.app.name))
        .collect();
    let groups = index.groups.values();
    says.extend(groups.map(|g| format!("{} is right", g.group.name)));
    says.extend(apps.clone().flat_map(Entry::not_yet));
    let pages = index.groups.values().filter(|g| g.page.is_some());
    says.extend(pages.map(|g| not_drawn(&g.group.name)));
    let none = apps.filter(|e| e.versions.is_none());
    says.extend(none.map(Entry::no_version));
    Ok(says)
}

/// One app's, or every word that no machine carries out yet.
pub fn manifest_of(entry: &Entry) -> Result<Value, Vec<String>> {
    let app = &entry.app;
    let mut b = Bridge {
        app,
        entry,
        not_yet: Vec::new(),
    };
    let m = b.all();
    if !b.not_yet.is_empty() {
        let say = |word: &String| format!("{}: {word} is not carried out yet", app.id);
        return Err(b.not_yet.iter().map(say).collect());
    }
    manifest::read(&app.id, m).map_err(|why| vec![why])
}

/// The versions the folder itself names, by the name each is held under.
pub fn images(entry: &Entry, platform: &str) -> BTreeMap<String, String> {
    let images = entry.versions.iter().flat_map(|v| v.images(platform));
    images
        .map(|(name, image)| (part_name(&entry.app.id, name), image))
        .collect()
}

/// The same versions as the tested list has its own: by the name each is held
/// under, for every computer.
pub fn versions(entry: &Entry) -> impl Iterator<Item = (String, Thing)> + '_ {
    let things = entry.versions.iter().flat_map(|v| &v.things);
    things.map(|(name, thing)| (part_name(&entry.app.id, name), thing.clone()))
}

/// What is said where nobody does a job it cannot be without, by the role the
/// manifests of today call it.
pub fn unmet(index: &Index, entry: &Entry) -> BTreeMap<&'static str, String> {
    let needs = entry.app.needs.iter().filter(|(_, n)| n.optional.is_none());
    needs
        .filter_map(|(offer, _)| {
            let (_, role) = ROLES.iter().find(|(name, _)| name == offer)?;
            Some((*role, index.nobody(&entry.app.name, offer)))
        })
        .collect()
}

struct Bridge<'a> {
    app: &'a App,
    entry: &'a Entry,
    not_yet: Vec<String>,
}

/// An object with only the words that have something to say.
fn said(words: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    let some = |v: &Value| match v {
        Value::Null => false,
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => true,
    };
    let words = words.into_iter().filter(|(_, v)| some(v));
    words
        .map(|(k, v)| (k.into(), v))
        .collect::<Map<_, _>>()
        .into()
}

impl Bridge<'_> {
    fn not_yet(&mut self, word: impl Into<String>) {
        self.not_yet.push(word.into());
    }

    fn all(&mut self) -> Value {
        let app = self.app;
        for (name, _) in app.addresses.iter().filter(|(name, _)| *name != "web") {
            self.not_yet(format!("addresses.{name}"));
        }
        let web = app.addresses.get("web");
        if web.is_some_and(|w| w.direct.is_some()) {
            self.not_yet("addresses.web.direct");
        }
        if app.runs.is_empty() {
            self.not_yet("an app that runs nothing");
        }
        json!({
            "version": 4,
            "kind": "app",
            "id": app.id,
            "name": app.name,
            // Where its picture is asked for, on every page.
            "icon": format!("icons/{}", app.id),
            "settings": self.settings(web),
            "needs": self.needs(web),
            "provides": self.offers(),
            "secrets": app.secrets.iter().map(|(name, s)| {
                (name.clone(), match s.ask {
                    None => json!({"source": "generated"}),
                    Some(_) => json!({"source": "entered", "variable": "VALUE", "required": !s.optional}),
                })
            }).collect::<Map<_, _>>(),
            "resources": self.resources(),
            "components": app.things.iter().map(|(name, t)| (name.clone(), json!({
                "project": t.source.at, "repository": t.from.at, "pin": part_name(&app.id, name),
            }))).collect::<Map<_, _>>(),
            "runs": self.runs(),
            "services": web.map(|w| json!({"web": self.web(w)})).unwrap_or(json!({})),
            "clients": self.clients(),
            "faces": {"pages": {app.id.clone(): {
                "category": app.category.rail(), "order": 500, "view": "generic",
            }}},
            "updates": {"releases": self.releases()},
        })
        .as_object()
        .cloned()
        .map(|mut m| {
            if let Some(scrape) = self.scrape() {
                m.insert("scrape".into(), scrape);
            }
            m.into()
        })
        .unwrap_or_default()
    }

    fn settings(&self, web: Option<&Address>) -> Value {
        let mut all: Map<_, _> = self
            .app
            .settings
            .iter()
            .map(|(name, s)| {
                let kind = match &s.default {
                    Value::Bool(_) => "boolean",
                    Value::Number(_) => "integer",
                    _ if !s.choices.is_empty() => "enum",
                    _ => "string",
                };
                let mut spec =
                    json!({"type": kind, "scope": "box", "label": s.label, "default": s.default});
                if kind == "enum" {
                    spec["choices"] = json!(s.choices);
                }
                (name.clone(), spec)
            })
            .collect();
        if web.is_some_and(|w| w.sign_in == Some(SignIn::Home)) {
            all.insert(
                WHO.into(),
                json!({
                    "type": "stringList", "scope": "box", "default": ["admins"],
                    "label": "Who may open it: groups of the home's sign-in",
                }),
            );
        }
        all.into()
    }

    fn needs(&mut self, web: Option<&Address>) -> Value {
        let app = self.app;
        let need = |role: &str, optional: Option<&String>, why: &str| {
            json!({
                "role": role, "version": 1,
                "missing": if optional.is_some() { "degrade" } else { "block" },
                "reason": optional.map_or(why, String::as_str),
            })
        };
        let mut all = Map::new();
        for (offer, n) in &app.needs {
            let known = ROLES.iter().find(|(name, _)| name == offer);
            // One that can be missing is missing: no home has this role, so
            // `without` tells what the app does not do.
            let later = format!("{offer}-later");
            let role = match known {
                Some((_, role)) => role,
                None if is_later(offer) => later.as_str(),
                None => offer.as_str(),
            };
            // Through a VPN or not at all: with a way out of its own it would
            // do what it says it must not.
            if is_later(offer) && (n.optional.is_none() || offer == "exit") {
                self.not_yet(format!("needs.{offer}"));
            }
            if offer == "database" && !is_a_database(&app.id) {
                self.not_yet(format!("needs.database: for an id like {}", app.id));
            }
            if !n.also.is_empty() || !n.extensions.is_empty() {
                self.not_yet(format!("needs.{offer}: more than one database"));
            }
            let why = format!("{} needs it.", app.name);
            all.insert(offer.clone(), need(role, n.optional.as_ref(), &why));
        }
        if let Some(web) = web {
            let why = "People open it.";
            all.insert("http".into(), need("ingress", None, why));
            if web.sign_in == Some(SignIn::Home) {
                let why = "The home asks who it is, before the app is reached.";
                all.insert("login".into(), need("sign-in", None, why));
            }
        }
        all.into()
    }

    fn offers(&mut self) -> Value {
        let offers = self.app.offers.iter();
        let keyed: Vec<_> = offers.clone().filter(|(_, o)| o.key.is_some()).collect();
        for (name, _) in keyed {
            self.not_yet(format!("offers.{name}.key"));
        }
        offers
            .map(|(name, o)| (name.clone(), json!({"run": o.run, "port": o.port})))
            .collect::<Map<_, _>>()
            .into()
    }

    /// Where each folder and file is seen, by its place: mount -> (own, target).
    fn places(&self) -> BTreeMap<String, (String, String)> {
        let mut all: BTreeMap<String, (String, String)> = BTreeMap::new();
        for (run, r) in &self.app.runs {
            for (own, target) in r.folders.iter().chain(&r.files) {
                let is = (own.clone(), target.clone());
                if all.values().any(|other| *other == is) {
                    continue;
                }
                let name = match all.contains_key(own) {
                    true => format!("{own}-{run}"),
                    false => own.clone(),
                };
                all.insert(name, is);
            }
        }
        all
    }

    fn resources(&mut self) -> Value {
        let app = self.app;
        let mut all = Map::new();
        for (mount, (own, target)) in self.places() {
            let resource = match app.folders.get(&own) {
                Some(f) => {
                    if f.shared.is_some() {
                        self.not_yet(format!("folders.{own}.shared"));
                    }
                    said([
                        ("kind", json!(f.keeps)),
                        ("uid", f.uid.into()),
                        ("target", target.into()),
                        ("folder", (mount != own).then_some(own).into()),
                        ("mode", f.read_only.then_some("ro").into()),
                    ])
                }
                None => {
                    let file = &app.files[&own];
                    let from = file.from.as_ref().map(|f| &self.entry.files[f]);
                    let text = file.text.as_ref().or(from).cloned().unwrap_or_default();
                    json!({"text": old_names(&text), "target": target})
                }
            };
            all.insert(mount, resource);
        }
        all.into()
    }

    fn runs(&mut self) -> Value {
        let app = self.app;
        let places = self.places();
        let mount = |own: &String, target: &String| {
            let mut all = places.iter();
            let found = all.find(|(_, is)| (&is.0, &is.1) == (own, target));
            found.map(|(name, _)| name.clone())
        };
        let mut all = Map::new();
        for (name, r) in &app.runs {
            if r.when.is_some() {
                self.not_yet(format!("runs.{name}.when"));
            }
            let mounts = r.folders.iter().chain(&r.files);
            let mut run = said([
                ("dependsOn", json!(r.depends_on)),
                ("ready", json!(r.ready)),
                ("arguments", json!(r.arguments)),
                ("stopSeconds", json!(r.stop_seconds)),
                ("limits", said([("memoryMb", json!(r.memory_mb))])),
            ]);
            run["component"] = app.thing_of(name).into();
            run["mounts"] = mounts.filter_map(|(own, to)| mount(own, to)).collect();
            // A variable goes with its need.
            let later = |value: &str| {
                names::all(value).any(|n| {
                    n.strip_prefix("need.")
                        .is_some_and(|n| n.split('.').next().is_some_and(is_later))
                })
            };
            let values = r.environment.iter().filter(|(_, v)| !later(v));
            run["environment"] = values
                .map(|(k, v)| (k.clone(), old_names(v).into()))
                .collect::<Map<_, _>>()
                .into();
            all.insert(name.clone(), run);
        }
        all.into()
    }

    fn web(&self, w: &Address) -> Value {
        let home = w.sign_in == Some(SignIn::Home);
        let who = w.signed_in_as.as_ref();
        said([
            ("run", json!(w.run)),
            ("port", json!(w.port)),
            ("healthPath", json!(w.health)),
            ("reach", "home".into()),
            ("signIn", if home { "box" } else { "own" }.into()),
            ("groups", home.then_some(WHO).into()),
            (
                "description",
                home.then_some(&self.app.about).cloned().into(),
            ),
            // Whether it is reached from outside is the home's choice.
            ("allowPublic", home.then_some(true).into()),
            ("open", json!(w.open)),
            ("signedInAs", json!(who)),
            // Whoever could reach it beside the proxy could say who they are.
            ("isolated", who.map(|_| true).into()),
        ])
    }

    /// An app that asks by itself who it is.
    fn clients(&self) -> Value {
        let Some(n) = self.app.needs.get("sign-in") else {
            return json!({});
        };
        json!({self.app.id.clone(): said([
            ("name", json!(self.app.name)),
            ("description", json!(self.app.about)),
            ("callbacks", json!(n.callbacks)),
            ("logout", json!(n.logout)),
            ("launch", json!(n.launch)),
        ])})
    }

    fn scrape(&self) -> Option<Value> {
        let n = self.app.needs.get("metrics")?;
        let (run, port) = self.app.answers(n)?;
        // At the address people open, it is read there.
        let web = self.app.addresses.get("web");
        let there = web.is_some_and(|w| (w.run.as_str(), w.port.get()) == (run, port));
        Some(said([
            ("path", json!(n.path)),
            ("run", (!there).then_some(run).into()),
            ("port", (!there).then_some(port).into()),
        ]))
    }

    /// Where the notes of each version are read, by the container that runs it.
    fn releases(&self) -> Value {
        let mut all = Map::new();
        for name in self.app.runs.keys() {
            let thing = self.app.thing_of(name);
            let t = &self.app.things[thing];
            let prefix = t
                .source
                .tag
                .as_ref()
                .and_then(|t| t.split_once("{version}"));
            let container = part_name(&self.app.id, name);
            let (repo, kind) = match t.source.kind {
                News::Github => (&t.source.at, None),
                News::GithubTags => (&t.source.at, Some("tags")),
                // The registry says which versions there are, and no notes.
                News::Image => continue,
            };
            all.insert(
                container,
                said([
                    ("repo", json!(repo)),
                    (
                        "tagPrefix",
                        prefix.map(|(p, _)| p).filter(|p| !p.is_empty()).into(),
                    ),
                    ("kind", kind.into()),
                    ("container", true.into()),
                ]),
            );
        }
        all.into()
    }
}

/// The database of an app and who owns it are called like the app, and the
/// cluster takes no `-` and has names of its own.
fn is_a_database(id: &str) -> bool {
    !id.contains('-') && !matches!(id, "postgres" | "template0" | "template1")
}

/// A text with its names as the resolver knows them.
fn old_names(text: &str) -> String {
    parts(text)
        .into_iter()
        .map(|part| match part {
            Part::Text(text) => text.to_owned(),
            Part::Name("need.sign-in.url") => "@home.sign-in.url@".into(),
            Part::Name(name) => format!("@{name}@"),
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use daedalus_folders::Tree;
    use std::path::Path;

    /// An app nobody here has heard of (nix/tests/folders).
    fn index() -> Index {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nix/tests/folders");
        Root::on_disk(From::Own, &at).walk()
    }

    pub(crate) fn notes() -> Value {
        manifests(&mut index()).remove("notes").unwrap()
    }

    /// Notes, with other words in its app.json.
    fn with(change: impl Fn(&mut Value)) -> Index {
        let entry = &index().apps["notes"];
        let mut app = json!(entry.app);
        change(&mut app);
        let mut files = Tree::from([
            ("notes/app.json".into(), app.to_string().into_bytes()),
            ("notes/icon.svg".into(), entry.picture.clone()),
        ]);
        for (name, text) in &entry.files {
            files.insert(format!("notes/{name}"), text.clone().into_bytes());
        }
        Root::packed(From::Own, files).walk()
    }

    /// Every folder that comes with Daedalus becomes one the resolver takes.
    #[test]
    fn ours_are_all_carried_out() {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nix/modules");
        let mut index = Root::on_disk(From::Daedalus, &at).walk();
        manifests(&mut index);
        assert_eq!(index.problems, []);
    }

    #[test]
    fn an_unknown_app_is_one_the_resolver_reads() {
        let m = notes();
        assert_eq!(m["services"]["web"]["groups"], WHO);
        assert_eq!(m["settings"][WHO]["default"], json!(["admins"]));
        assert_eq!(m["settings"]["language"]["choices"], json!(["en", "es"]));
        assert_eq!(m["secrets"]["key"]["source"], "generated");
        assert_eq!(m["resources"]["data"]["kind"], "state");
        assert!(m["resources"]["rules"]["text"].is_string());
        assert_eq!(m["runs"]["notes"]["limits"]["memoryMb"], 128);
        assert_eq!(m["needs"]["metrics"]["missing"], "degrade");
        assert_eq!(m["scrape"]["path"], "/metrics");
        assert_eq!(
            m["updates"]["releases"]["notes"]["repo"],
            json!("example/notes")
        );
    }

    #[test]
    fn its_versions_and_what_nobody_does() {
        let index = index();
        let entry = &index.apps["notes"];
        let is = &images(entry, "linux-x64")["notes"];
        assert!(is.starts_with("docker.io/example/notes:1.4.0@sha256:1111"));
        assert!(images(entry, "darwin-arm64").is_empty());
        // The metrics can be missing.
        assert!(unmet(&index, entry).is_empty());

        let index = with(|app| {
            app["needs"]["mail"] = json!({});
            app["runs"]["notes"]["environment"]["MAIL"] = json!("@need.mail.host@");
        });
        assert_eq!(index.problems, []);
        let why = &unmet(&index, &index.apps["notes"])["mail"];
        assert_eq!(
            why,
            "Notes needs a mail sender, and no app here offers one. \
             Add an app that offers \"mail\""
        );
    }

    /// A word that is right and that no machine carries out yet stops that app,
    /// and says which.
    #[test]
    fn a_word_of_later_is_said() {
        let mut index = with(|app| {
            app["addresses"]["admin"] =
                json!({"run": "notes", "port": 9, "health": "/", "signIn": "home"});
        });
        assert_eq!(index.problems, []);
        assert!(manifests(&mut index).is_empty());
        assert!(index.apps.is_empty());
        let said: Vec<_> = index.problems.iter().map(|p| p.says.as_str()).collect();
        assert_eq!(said, ["notes: addresses.admin is not carried out yet"]);
    }

    /// Each need of the contract is met by somebody, named in what the app goes
    /// without, or stops the app. None is dropped in silence.
    #[test]
    fn no_need_is_dropped_in_silence() {
        let asks = |offer: &str, optional: bool| {
            let mut need = match offer {
                "sign-in" => json!({"callbacks": ["/back"]}),
                "exit" | "graphics" => json!({"runs": ["notes"]}),
                "dashboards" => json!({"show": ["files/rules.txt"]}),
                _ => json!({}),
            };
            if optional {
                need["optional"] = "It does less.".into();
            }
            let gives = needs::gives(offer).first();
            let index = with(|app| {
                app["needs"] = json!({});
                app["needs"][offer] = need.clone();
                if let Some(field) = gives {
                    let value = format!("@need.{offer}.{field}@");
                    app["runs"]["notes"]["environment"]["GIVEN"] = value.into();
                }
            });
            assert_eq!(index.problems, [], "{offer}");
            manifest_of(&index.apps["notes"])
        };
        for needs::Offer { name, .. } in needs::OFFERS {
            let carried = ROLES.iter().find(|(offer, _)| offer == name);
            assert_eq!(carried.is_none(), needs::LATER.contains(name), "{name}");
            let stops = Err(vec![format!("notes: needs.{name} is not carried out yet")]);
            match carried {
                Some((_, role)) => {
                    for optional in [true, false] {
                        assert_eq!(asks(name, optional).unwrap()["needs"][name]["role"], *role);
                    }
                }
                None => assert_eq!(asks(name, false), stops),
            }
            if carried.is_none() && *name != "exit" {
                let m = asks(name, true).unwrap();
                let need = &m["needs"][name];
                assert_eq!(need["missing"], "degrade");
                assert_eq!(need["reason"], "It does less.");
                // No module of any home has this role.
                assert_eq!(need["role"], format!("{name}-later"));
                assert!(m["runs"]["notes"]["environment"].get("GIVEN").is_none());
            }
        }
        // Even one that says it can be without: it never gets its own way out.
        let exit = asks("exit", true).unwrap_err();
        assert_eq!(exit, ["notes: needs.exit is not carried out yet"]);
    }

    #[test]
    fn a_database_has_a_name_the_cluster_takes() {
        for (id, takes) in [("notes", true), ("my-notes", false), ("postgres", false)] {
            assert_eq!(is_a_database(id), takes, "{id}");
        }
    }

    /// What `check` says to the person who writes one.
    #[test]
    fn a_folder_is_checked_alone() {
        let at = |f: &str| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../nix/tests")
                .join(f)
        };
        let page = "Notes brings a page.json. This home does not draw it yet, and shows the page every app has";
        assert_eq!(
            check(&at("folders/notes")).unwrap(),
            ["Notes is right", page]
        );
        assert_eq!(
            told(with(|app| {
                app["runs"]["notes"]["internet"] = false.into();
                app["needs"]["graphics"] =
                    json!({"runs": ["notes"], "optional": "Pictures take longer."});
            }))
            .unwrap(),
            [
                "Notes is right",
                "Notes says it needs no internet. This home does not hold it back yet",
                "Notes asks for a graphics chip. This home cannot give it yet. Pictures take longer",
                "notes: nobody said which version works. Add versions.json, or choose one on its page",
            ]
        );
        // Code is only for what comes with Daedalus.
        assert_eq!(check(&at("folders-wrong/sealed")).unwrap_err().len(), 1);
        assert!(!check(&at("folders-wrong/torn")).unwrap_err().is_empty());
        assert!(check(&at("folders/nobody")).is_err());
    }

    #[test]
    fn a_page_of_a_group_is_said_too() {
        let desk = json!({"version": 5, "id": "desk", "name": "Desk", "about": "What is on it.", "category": "work"});
        let page = json!({"boards": [{"title": "Desk", "facts": [{"name": "Late", "value": "notes:all.late"}]}]});
        let mut files = Tree::from([
            ("desk/group.json".into(), desk.to_string().into_bytes()),
            ("desk/page.json".into(), page.to_string().into_bytes()),
            ("desk/icon.svg".into(), b"<svg/>".to_vec()),
        ]);
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nix/tests/folders/notes");
        for name in ["app.json", "icon.svg", "versions.json", "files/rules.txt"] {
            let bytes = std::fs::read(at.join(name)).unwrap();
            files.insert(format!("desk/notes/{name}"), bytes);
        }
        assert_eq!(
            told(Root::packed(From::Own, files).walk()).unwrap(),
            [
                "Notes is right",
                "Desk is right",
                "Desk brings a page.json. This home does not draw it yet, and shows the page every app has",
            ]
        );
    }
}
