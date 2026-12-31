//! What the apps of the catalog say of themselves, read as they are in the tree.
use super::*;
use crate::controller::folders::Folders;
use serde_json::json;
use std::path::Path;

const SERVER: &str = "server";

/// Every app of the catalog, as the host exports it.
pub(crate) fn catalog() -> Placing {
    let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nix/modules");
    let (mut apps, mut images) = (BTreeMap::new(), BTreeMap::new());
    let mut all = Folders::read(std::iter::empty(), &Default::default()).manifests;
    for folder in std::fs::read_dir(modules).unwrap() {
        let folder = folder.unwrap().path();
        let id = folder.file_name().unwrap().to_str().unwrap().to_owned();
        if let Ok(text) = std::fs::read_to_string(folder.join("module.json")) {
            let manifest = daedalus_plan::manifest::parse(&id, &text).unwrap();
            all.insert(id, manifest);
        }
    }
    for (id, manifest) in all {
        if manifest["kind"] != "app" {
            continue;
        }
        for (_, c) in records(&manifest["components"]) {
            if let (Some(pin), Some(from)) = (c["pin"].as_str(), c["repository"].as_str()) {
                let digest = "0".repeat(64);
                images.insert(pin.to_owned(), format!("{from}:1.0@sha256:{digest}"));
            }
        }
        let settings = records(&manifest["settings"])
            .filter_map(|(k, s)| Some((k.clone(), s.get("default")?.clone())))
            .collect();
        let entry = Entry {
            enabled: false,
            folders: vec![],
            settings: manifest.get("native").is_none().then_some(settings),
            files: BTreeMap::new(),
            manifest,
        };
        apps.insert(id, entry);
    }
    Placing {
        computer: SERVER.into(),
        timezone: "Europe/Lisbon".into(),
        images,
        domains: BTreeMap::new(),
        models: false,
        apps,
        own: None,
    }
}

impl Placing {
    /// With another word in an app's own file.
    pub(crate) fn word(mut self, app: &str, at: &str, value: Value) -> Self {
        let entry = self.apps.get_mut(app).unwrap();
        let (parent, key) = at.rsplit_once('/').unwrap();
        let of = entry.manifest.pointer_mut(parent).unwrap();
        of[key] = value;
        self
    }
    pub(crate) fn here(mut self, app: &str, enabled: bool, folders: Vec<PathBuf>) -> Self {
        let entry = self.apps.get_mut(app).unwrap();
        (entry.enabled, entry.folders) = (enabled, folders);
        self
    }
}

/// The catalog with the test folder's app, on the server as well.
fn with_notes() -> Placing {
    with("folders", "notes")
}

/// The catalog with one app of a test's folders.
pub(crate) fn with(root: &str, app: &str) -> Placing {
    let at = format!("{}/../nix/tests/{root}", env!("CARGO_MANIFEST_DIR"));
    let folders = Folders::read(std::iter::once(at.into()), &Default::default());
    let mut all = catalog();
    let notes = &folders.index.apps[app];
    let images = daedalus_plan::folder::images(notes, "linux-x64");
    all.images.extend(images);
    let entry = Entry {
        enabled: true,
        folders: vec![],
        settings: Some(Map::new()),
        files: notes.files.clone(),
        manifest: folders.manifests[app].clone(),
    };
    all.apps.insert(app.into(), entry);
    all.own = Some(folders.versions);
    all
}

/// An app of the home's own folder has a build for each processor, and gets
/// the one of the computer it goes to.
#[test]
fn an_app_of_the_home_gets_the_build_of_that_computer() {
    let all = with_notes();
    for (processor, digit) in [("amd64", "1"), ("arm64", "2")] {
        let plan = all
            .plan("notes", "studio", Some(processor), &[], &Answers::new())
            .unwrap();
        let image = &plan.apps["notes"].runs["notes"].image;
        assert!(image.ends_with(&digit.repeat(64)), "{processor}: {image}");
    }
}

#[test]
fn an_app_says_itself_whether_another_computer_can_run_it() {
    let all = catalog();
    let (mut can, mut cannot) = (vec![], vec![]);
    for id in all.apps.keys() {
        match &all.cannot(id)[..] {
            [] => can.push(id.as_str()),
            why => cannot.extend(why.iter().map(|w| (id.as_str(), w.clone()))),
        }
    }
    // A folder of the contract runs anywhere, and one of before says it itself.
    // One that is only code runs nowhere: the computers read for it.
    let mut folders = Folders::read(std::iter::empty(), &Default::default()).manifests;
    folders.retain(|_, m| m["kind"] == "app");
    can.retain(|id| !folders.contains_key(*id));
    assert_eq!(can, ["memos"]);
    // One that is told who opens it runs only where the sign-in can tell it.
    for (id, app) in &folders {
        // The server asks its models itself.
        let mut needs = app["needs"].as_object().into_iter().flatten();
        if needs.any(|(_, need)| need["offer"] == "models") {
            assert_ne!(all.cannot(id), Vec::<String>::new(), "{id}");
            continue;
        }
        let told = !app["services"]["web"]["signedInAs"].is_null();
        let why = "It has to be told who opens it, and only server can tell it yet.";
        assert_eq!(
            all.cannot(id),
            if told { vec![why] } else { vec![] },
            "{id}"
        );
    }
    // What an app of NixOS needs of it is said, never an app's or a file's word.
    let why = |id: &str| all.cannot(id).join(" ");
    assert_eq!(
        why("minecraft"),
        "It needs NixOS, for a port open to the internet and jobs at set times."
    );
    assert_eq!(
        why("ryot"),
        "It keeps its data in the database of server, with other apps."
    );
    assert_eq!(
        why("recyclarr"),
        "It works with other apps, and those are on server."
    );
    for (id, why) in &cannot {
        assert!(!why.starts_with("It has no plan"), "{id}: {why}");
        assert!(
            why.ends_with('.') && !why.contains(['`', '/', '_']),
            "{id}: {why}"
        );
    }
    assert_eq!(all.cannot("nobody"), ["The catalog has no such app."]);
}

/// A Mac gives its apps what they ask for: one that asks for nothing would
/// share what the others asked for.
#[test]
fn an_app_another_computer_can_run_says_how_much_memory_each_part_needs() {
    let all = catalog();
    for id in all.apps.keys() {
        let asks: Vec<String> = all.apps[id].asks().into_iter().map(|a| a.id).collect();
        let yes = all.apps[id].asked().whole(|_| Some(true));
        if let Ok(plan) = all.plan(id, "studio", None, &asks, &yes) {
            for (run, r) in &plan.apps[id].runs {
                let memory = r.limits.as_ref().and_then(|l| l.memory_mb);
                assert!(memory.is_some(), "{id}: {run} says no memoryMb");
            }
        }
    }
}

#[test]
fn a_word_in_its_file_changes_the_answer() {
    let mail = json!({"offer": "mail", "version": 1, "missing": "block", "reason": "It sends."});
    let all = catalog().word("memos", "/needs/mail", mail);
    assert_eq!(
        all.cannot("memos"),
        ["It has to send mail, and only server can."]
    );
    let all = catalog().word("memos", "/native", json!({"requires": {"devices": 1}}));
    assert_eq!(
        all.cannot("memos"),
        ["It needs NixOS, for what is plugged into it."]
    );
    let mut all = catalog();
    all.images.remove("memos-database");
    assert_eq!(
        all.cannot("memos"),
        ["server has not chosen a version of it yet."]
    );
}

#[test]
fn the_plan_is_for_that_computer_alone_and_has_no_value() {
    let plan = catalog()
        .plan("memos", "studio", None, &[], &Answers::new())
        .unwrap();
    assert_eq!(plan.machine, "studio");
    assert_eq!(plan.apps.keys().collect::<Vec<_>>(), ["memos"]);
    let app = &plan.apps["memos"];
    let route = app.route.as_ref().unwrap();
    assert_eq!(
        (route.name.as_str(), &route.door),
        ("memos.localhost", &None)
    );
    assert_eq!(route.who, daedalus_plan::document::Who::Devices);
    // Its password is a name; the computer makes the value (10.12).
    let text = serde_json::to_string(&plan).unwrap();
    assert!(text.contains(r#""POSTGRES_PASSWORD""#), "{text}");
    assert!(!text.contains(SERVER), "{text}");
}

#[test]
fn the_apps_own_files_travel_in_the_plan() {
    let plan = with_notes()
        .plan("notes", "studio", None, &[], &Answers::new())
        .unwrap();
    let file = plan.apps["notes"].files.values().next().unwrap();
    assert!(file.asset.is_none());
    let rules = "The time zone is Europe/Lisbon.\n";
    assert!(matches!(&file.text, Some(Filled::Text(t)) if t == rules));
}

#[test]
fn what_is_at_the_server_is_seen() {
    let dir = std::env::temp_dir().join(format!("daedalus-placing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let folder = dir.join("rows");
    let there = |on: bool| {
        catalog()
            .here("memos", on, vec![folder.clone()])
            .at_the_server("memos")
    };
    assert_eq!(there(false), None);
    std::fs::create_dir(&folder).unwrap();
    assert_eq!(there(false), None, "an empty folder is no data");
    std::fs::write(folder.join("one"), "").unwrap();
    assert_eq!(there(false), Some(There::Data));
    assert_eq!(there(true), Some(There::On));
    // What cannot be looked into is not taken for nothing.
    let file = folder.join("one");
    let odd = catalog().here("memos", false, vec![file]);
    assert_eq!(odd.at_the_server("memos"), Some(There::Data));
    std::fs::remove_dir_all(dir).unwrap();
}
