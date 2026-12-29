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

/// One of ours whose code is in the program each computer runs.
fn sky() -> (Value, Value) {
    let app = json!({
        "version": 5, "id": "sky", "name": "Night Sky", "about": "What is up there.",
        "category": "games",
        "needs": {"assistants": {"optional": "No assistant sees it.", "about": "The sky."}},
    });
    let code = json!({
        "reader": {"protocol": 2, "systems": ["macos"]}, "connector": "Sky", "order": 30,
        "keeps": {
            "sky_nights": {"key": ["night"]},
            "sky_stars": {"key": ["night", "n"], "detailOf": "sky_nights", "by": "night", "days": 9},
        },
    });
    (app, code)
}

fn brought(from: From, (app, code): (Value, Value)) -> Index {
    let files = [("app.json", app), ("code/code.json", code)];
    let files = files.map(|(name, v)| (format!("sky/{name}"), v.to_string().into_bytes()));
    let icon = ("sky/icon.svg".into(), b"<svg/>".to_vec());
    Root::packed(from, files.into_iter().chain([icon]).collect()).walk()
}

#[test]
fn code_of_ours_is_a_switch_a_page_tables_and_tools() {
    let index = brought(From::Daedalus, sky());
    assert_eq!(index.problems, []);
    assert_eq!(index.apps["sky"].not_yet(), [""; 0]);
    let m = manifest_of(&index.apps["sky"]).unwrap();
    assert_eq!(m["kind"], "feature");
    assert_eq!(m["agent"]["protocol"], 2);
    assert_eq!(m["settings"]["machines"]["default"], true);
    assert_eq!(m["needs"]["assistants"]["role"], "ai-gateway");
    assert_eq!(m["needs"]["assistants"]["missing"], "degrade");
    let page = json!({"category": "gaming", "order": 30, "label": "Night Sky"});
    assert_eq!(m["faces"]["pages"]["sky"], page);
    assert_eq!(m["keeps"]["sky_stars"]["days"], 9);
    let tools = json!({"connector": "Sky", "description": "The sky."});
    assert_eq!(m["tools"], tools);
}

#[test]
fn code_is_ours_alone_and_says_what_it_is() {
    // A home's own never gets as far as its code.json.
    let own = brought(From::Own, sky());
    assert!(own.apps.is_empty());
    let only = "sky: \"code/\" is only for folders that come with Daedalus";
    assert!(own.problems.iter().any(|p| p.says == only));
    // A word nobody reads.
    let (app, mut code) = sky();
    code["readers"] = json!(1);
    assert_eq!(brought(From::Daedalus, (app, code)).problems.len(), 1);
    // What it would drop, it says.
    let (mut app, code) = sky();
    app["settings"] = json!({"loud": {"label": "Loud", "default": true}});
    let index = brought(From::Daedalus, (app, code));
    let why = manifest_of(&index.apps["sky"]).unwrap_err();
    assert_eq!(
        why,
        ["sky: code/ beside runs, settings or addresses is not carried out yet"]
    );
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
