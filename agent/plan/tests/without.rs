//! Every app's folder taken out, each in its turn: ours, and two that nobody
//! here has heard of, one of them in a group. Whatever is left is what it was,
//! word for word. So a folder that comes in changes no other either. An app
//! that needed what the one that went did says so, and does not name it.
//!
//! What code that is built needs of a folder is seen at night, when it is built
//! without it (dev.d/without.sh). What names one: agent/guards.

use daedalus_folders::{walk, From, Root, Tree};
use daedalus_plan::folder;
use daedalus_plan::manifest;
use daedalus_plan::resolve::{resolve, Input};
use daedalus_plan::rows;
use serde_json::{from_value, json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Ids = BTreeSet<String>;

/// Every folder there is, by the path of each file.
#[derive(Clone)]
struct Folders {
    ours: Tree,
    own: Tree,
}

/// What the reader says of them.
#[derive(Clone)]
struct Read {
    apps: Map<String, Value>,
    groups: Map<String, Value>,
    /// What the resolver takes for each app, also for one with a module.json.
    modules: BTreeMap<String, Value>,
}

fn add(tree: &mut Tree, at: &Path, to: &str) {
    for entry in std::fs::read_dir(at).unwrap_or_else(|e| panic!("{}: {e}", at.display())) {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        let to = format!("{to}{name}");
        if path.is_dir() {
            add(tree, &path, &(to + "/"));
        } else {
            tree.insert(to, std::fs::read(&path).unwrap());
        }
    }
}

fn all() -> Folders {
    let nix = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nix");
    let (mut ours, mut own) = (Tree::new(), Tree::new());
    add(&mut ours, &nix.join("modules"), "");
    add(&mut own, &nix.join("tests/folders"), "");
    // A group, with an app in it that is told who came.
    for file in ["group.json", "icon.svg"] {
        let bytes = std::fs::read(nix.join("tests/folders-met/desk").join(file)).unwrap();
        own.insert(format!("desk/{file}"), bytes);
    }
    add(
        &mut own,
        &nix.join("tests/folders-taken/badge"),
        "desk/badge/",
    );
    Folders { ours, own }
}

impl Folders {
    /// What can be taken out: a folder, or one in a group. `notes/`, `desk/badge/`.
    fn each(&self) -> BTreeSet<String> {
        let mut each = BTreeSet::new();
        for file in self.ours.keys().chain(self.own.keys()) {
            let is = ["app.json", "group.json", "module.json"];
            let folder = is.iter().find_map(|f| file.strip_suffix(f));
            each.extend(folder.filter(|f| f.ends_with('/')).map(String::from));
        }
        each
    }

    fn without(&self, folder: &str) -> Self {
        let mut left = self.clone();
        for tree in [&mut left.ours, &mut left.own] {
            tree.retain(|file, _| !file.starts_with(folder));
        }
        left
    }

    fn text(&self, file: &str) -> Option<&str> {
        let bytes = self.ours.get(file).or_else(|| self.own.get(file))?;
        std::str::from_utf8(bytes).ok()
    }

    fn read(&self) -> Read {
        let ours = Root::packed(From::Daedalus, self.ours.clone());
        let own = Root::packed(From::Own, self.own.clone());
        let mut index = walk(&[ours, own]);
        let mut modules = folder::manifests(&mut index);
        assert_eq!(index.problems, []);
        // The ones that are no folder of the contract yet (17.10).
        for file in self.ours.keys() {
            let Some(id) = file.strip_suffix("/module.json") else {
                continue;
            };
            let m = manifest::parse(id, self.text(file).unwrap()).unwrap();
            modules.insert(id.into(), m);
        }
        let object = |v: Value| v.as_object().unwrap().clone();
        Read {
            apps: object(json!(index.apps)),
            groups: object(json!(index.groups)),
            modules,
        }
    }
}

fn keys(v: &Value) -> impl Iterator<Item = &String> {
    v.as_object().into_iter().flatten().map(|(k, _)| k)
}
fn values(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_object().into_iter().flatten().map(|(_, v)| v)
}

/// The plan of one computer where these apps are on, or why there is none.
fn plan(folders: &Folders, read: &Read, on: &Ids) -> Result<Value, Vec<String>> {
    let (mut offers, mut images) = (BTreeMap::new(), Map::new());
    let (mut homes, mut addresses) = (Map::new(), Map::new());
    let (mut apps, row) = (BTreeMap::new(), json!({"home": "box", "number": 1}));
    // The door may be the computer's own.
    for thing in ["settings", "door/box"] {
        homes.insert(thing.into(), row.clone());
    }
    for (id, m) in &read.modules {
        offers.extend(keys(&m["offers"]).map(|offer| (offer.clone(), id.clone())));
        for c in values(&m["components"]) {
            if let (Some(pin), Some(from)) = (c["pin"].as_str(), c["repository"].as_str()) {
                let image = format!("{from}:1@sha256:{}", "0".repeat(64));
                images.insert(pin.into(), json!(image));
            }
        }
        // Where an offer is met, as the home's rows say it (nix/lib/plan/rows.nix).
        if m["offers"].get("database").is_some() {
            homes.insert("database/box".into(), row.clone());
        }
        if m["offers"].get("sign-in").is_some() {
            homes.insert("sign-in".into(), row.clone());
            let at = json!({"app": "sign-in", "door": "box"});
            addresses.insert("id.example.org".into(), at);
        }
        if !on.contains(id) {
            continue;
        }
        homes.insert(rows::app(id, rows::main_part(m)), row.clone());
        if m["services"].get("web").is_some() {
            let name = format!("{id}.example.org");
            addresses.insert(name, json!({"app": id, "door": "box"}));
        }
        let secrets = m["secrets"].as_object().into_iter().flatten();
        let entered: Vec<_> = secrets
            .filter(|(_, s)| s["source"] == "entered")
            .map(|(name, _)| name)
            .collect();
        let files: BTreeMap<_, _> = values(&m["resources"])
            .filter_map(|r| r["asset"].as_str())
            .filter_map(|a| Some((a, folders.text(&format!("{id}/{a}"))?)))
            .collect();
        let choices = json!({"entered": entered, "files": files});
        apps.insert(id.clone(), from_value(choices).unwrap());
    }
    // Without a gateway the computer passes the models on itself.
    let models = !offers.contains_key("models");
    let row = json!({"timezone": "Etc/UTC", "images": images, "models": models});
    let home = json!({
        "computers": {"box": row},
        "domains": {"example.org": "cloudflare"},
        "addresses": addresses,
        "homes": homes,
        "mail": {"host": "smtp.example.org", "port": 587, "sender": "box@example.org"},
    });
    // The key that opens an app that is not on here is taken as given.
    let mut modules = read.modules.clone();
    for (_, m) in modules.iter_mut().filter(|(id, _)| !on.contains(*id)) {
        let keys: Vec<_> = values(&m["offers"]).map(|p| p["key"].clone()).collect();
        for key in keys.iter().filter_map(Value::as_str) {
            let variable = m["secrets"][key]["variable"].as_str().unwrap_or("VALUE");
            m["secrets"][key] = json!({"source": "generated", "variable": variable});
        }
    }
    let input = Input {
        machine: "box".into(),
        home: from_value(home).unwrap(),
        modules,
        offers,
        apps,
    };
    Ok(json!(resolve(&input)?.apps))
}

fn less(all: &Map<String, Value>, gone: &Ids) -> Map<String, Value> {
    let left = all.iter().filter(|(id, _)| !gone.contains(*id));
    left.map(|(id, v)| (id.clone(), v.clone())).collect()
}

/// Says which one is another, and not two whole homes.
fn same(folder: &str, now: &Map<String, Value>, before: &Map<String, Value>) {
    let ids = |m: &Map<_, _>| m.keys().cloned().collect::<Ids>();
    assert_eq!(ids(now), ids(before), "without {folder}");
    for (id, is) in now {
        assert_eq!(is, &before[id], "{id} is another without {folder}");
    }
}

#[test]
fn a_folder_goes_and_nothing_else_changes() {
    let folders = all();
    let read = folders.read();
    let one = |id: &String| Ids::from([id.clone()]);
    // Ours with code of their own are planned by it, and some need a choice.
    let on: Ids = (read.modules.keys())
        .filter(|id| plan(&folders, &read, &one(id)).is_ok())
        .cloned()
        .collect();
    for id in read.apps.keys().filter(|id| !on.contains(*id)) {
        // It may refuse a home where one of the others does something.
        let runs = |other: &String| {
            let mut less = read.clone();
            less.modules.remove(other);
            other != id && plan(&folders, &less, &one(id)).is_ok()
        };
        let why = plan(&folders, &read, &one(id));
        let runs = read.modules.keys().any(runs);
        assert!(runs, "{id} is a folder and cannot run: {why:?}");
    }
    let whole = plan(&folders, &read, &on).unwrap();
    let whole = whole.as_object().unwrap();

    let mut wrong = Vec::new();
    for folder in folders.each() {
        let left = folders.without(&folder);
        let now = left.read();
        let modules = read.modules.keys();
        let gone: Ids = modules
            .filter(|id| !now.modules.contains_key(*id))
            .cloned()
            .collect();
        assert!(!gone.is_empty(), "{folder} has no app");
        same(&folder, &now.apps, &less(&read.apps, &gone));
        // A group that stays has one app less in its lists.
        let group = Ids::from([folder.trim_end_matches('/').to_string()]);
        let mut groups = less(&read.groups, &group);
        for g in groups.values_mut() {
            for list in ["order", "suggest"] {
                if let Some(ids) = g["group"][list].as_array_mut() {
                    ids.retain(|id| !gone.contains(id.as_str().unwrap()));
                }
            }
        }
        same(&folder, &now.groups, &groups);

        // What it did for others: they are asked one by one.
        let did: Ids = (gone.iter())
            .flat_map(|id| keys(&read.modules[id]["offers"]).cloned())
            // Without a door each opens on its own computer.
            .filter(|offer| offer != "door")
            .collect();
        let asks = |id: &String| {
            let m = &read.modules[id];
            // A page behind the home's sign-in needs one, and does not say it again.
            let gate = (m["services"]["web"]["signIn"] == "box").then_some("sign-in");
            let mut offers = values(&m["needs"])
                .filter_map(|n| n["offer"].as_str())
                .chain(gate);
            offers.any(|offer| did.contains(offer))
        };
        let still = on.difference(&gone).cloned();
        let (asked, rest): (Ids, Ids) = still.partition(asks);
        let planned = plan(&left, &now, &rest)
            .unwrap_or_else(|why| panic!("without {folder}, nobody asked for it: {why:?}"));
        let but: Ids = gone.union(&asked).cloned().collect();
        same(&folder, planned.as_object().unwrap(), &less(whole, &but));
        for id in asked {
            let says = match plan(&left, &now, &one(&id)) {
                Ok(plan) => values(&plan[&id]["without"])
                    .map(Value::to_string)
                    .collect(),
                Err(why) => why,
            };
            // The computer passes the models on then: nothing is gone.
            if says.is_empty() && !did.contains("models") {
                wrong.push(format!(
                    "{id} asked for what {folder} did, and does not say that it is gone"
                ));
            }
            for name in gone
                .iter()
                .map(|id| read.modules[id]["name"].as_str().unwrap())
            {
                let named = says.iter().filter(|s| s.contains(name));
                wrong.extend(named.map(|s| format!("{id} names {name}, which is not here: {s}")));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Two files and nothing else make an app: its page, its address, its key.
#[test]
fn one_nobody_knows_is_whole() {
    let folders = all();
    let read = folders.read();
    let notes = plan(&folders, &read, &Ids::from(["notes".into()])).unwrap()["notes"].clone();
    assert_eq!(notes["route"]["name"], "notes.example.org");
    assert_eq!(notes["runs"]["notes"]["limits"]["memoryMb"], 128);
    assert!(notes["secrets"].get("key").is_some());
    assert_eq!(read.apps["notes"]["page"]["boards"][0]["title"], "Notes");
    assert_eq!(read.apps["badge"]["group"], "desk");
}
