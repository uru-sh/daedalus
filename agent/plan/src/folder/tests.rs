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

/// An app that is told who came (nix/tests/folders-taken).
pub(crate) fn badge() -> Value {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nix/tests/folders-taken");
    let mut index = Root::on_disk(From::Own, &at).walk();
    manifests(&mut index).remove("badge").unwrap()
}

/// Two apps as they were once: what a plan is made of is not the catalog's to
/// change, and either may leave it.
pub(crate) fn two() -> BTreeMap<String, Value> {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/folders");
    manifests(&mut Root::on_disk(From::Daedalus, &at).walk())
}

/// Notes with a part for assistants, which asks for a key and a file.
pub(crate) fn notes_with_tools() -> Value {
    let mut index = with(|app| {
        app["things"]["tools"] = app["things"]["notes"].clone();
        app["files"]["words"] = json!({"text": "all of them"});
        app["secrets"]["pass"] = json!({"ask": "A key of Notes.", "optional": true});
        app["needs"]["assistants"] =
            json!({"optional": "Nobody asks it.", "run": "tools", "port": 9000});
        app["runs"]["tools"] = json!({
            "when": "assistants",
            "internet": false,
            "files": {"words": "/words"},
            "environment": {"AT": "http://@part.notes.host@", "PASS": "@secret.pass@"},
        });
    });
    assert_eq!(index.problems, []);
    manifests(&mut index).remove("notes").unwrap()
}

/// Notes, with other words in its app.json.
fn with(change: impl Fn(&mut Value)) -> Index {
    with_files(change, &[])
}
fn with_files(change: impl Fn(&mut Value), more: &[(&str, Value)]) -> Index {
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
    for (name, is) in more {
        files.insert(format!("notes/{name}"), is.to_string().into_bytes());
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
    // And its page is right with its own samples.
    for (id, entry) in &index.apps {
        assert_eq!(entry.page_says, Vec::<String>::new(), "{id}");
    }
}

/// A file it is given inside a folder of its own: the folders on the way
/// are that folder's owner's.
#[test]
fn a_file_inside_a_folder_is_its_owners() {
    let of = |uid: u16, at: &str| {
        let index = with(|app| {
            app["folders"]["data"]["uid"] = uid.into();
            app["runs"]["notes"]["files"]["rules"] = at.into();
        });
        let m = manifest_of(&index.apps["notes"]).unwrap();
        let all = m["resources"].as_object().unwrap().values();
        let inside = all.filter(|r| r.get("target").is_none());
        let inside = inside.map(|r| format!("{} {}", r["folder"], r["uid"]));
        inside.collect::<Vec<_>>()
    };
    let both = ["\"data/a\" 911", "\"data/a/b\" 911"];
    assert_eq!(of(911, "/data/a/b/rules.txt"), both);
    assert!(of(911, "/data/rules.txt").is_empty());
    assert!(of(911, "/database/a/rules.txt").is_empty());
    assert!(of(0, "/data/a/rules.txt").is_empty());
}

/// An app writes to its folder also when a person's is given to it, unless it
/// says that it only looks.
#[test]
fn a_folder_is_written_to_unless_the_app_only_looks() {
    let mode = |only: Value| {
        let index = with(|app| app["folders"]["data"]["readOnly"] = only.clone());
        manifest_of(&index.apps["notes"]).unwrap()["resources"]["data"]["mode"].clone()
    };
    assert_eq!(mode(false.into()), "rw");
    assert_eq!(mode(true.into()), "ro");
}

/// Tools for assistants, by a name that can be in an address.
#[test]
fn what_it_offers_to_assistants() {
    let ask = |name: &str, need: Value, value: &str| {
        let index = with(|app| {
            app["name"] = name.into();
            app["needs"]["assistants"] = need.clone();
            app["runs"]["notes"]["environment"]["GIVEN"] = value.into();
        });
        assert_eq!(index.problems, []);
        manifest_of(&index.apps["notes"])
    };
    let bare = json!({"optional": "Nobody asks it."});
    let m = ask("My notes", bare.clone(), "").unwrap();
    assert_eq!(
        m["assistants"],
        json!({
            "name": "Mynotes", "about": "Keeps what you write, and finds it again.",
            "run": "notes", "port": 8080, "path": "/mcp",
        })
    );
    assert_eq!(
        ask("筆記", bare.clone(), "").unwrap()["assistants"]["name"],
        "notes"
    );
    let keyed = ask("Notes", bare, "@need.assistants.password@").unwrap_err();
    assert_eq!(
        keyed,
        ["notes: needs.assistants.password is not carried out yet"]
    );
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
    assert_eq!(m["needs"]["assistants"]["role"], "assistants");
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

/// What a page asks is a call of the app's own, one service for each key,
/// and no more of the answer than it takes.
#[test]
fn a_page_asks_its_own_app() {
    assert_eq!(
        notes()["calls"],
        json!({
            "services": {"s0": {"app": "notes"}},
            "calls": {
                "stats": {"service": "s0", "path": "/api/stats", "take": {"version": "about.version"}},
                "all": {"service": "s0", "path": "/api/notes", "take": {
                    "late": {"count": "notes", "where": {"due": {"before": "today"}}},
                    "last": {"list": "notes", "fields": {"title": "title"}, "first": 1},
                }},
            },
        })
    );
    let read = json!({"get": "/a", "key": {"header": "X-Api-Key", "secret": "key"}, "take": {
        "open": {"count": ".", "where": {"done": {"is": null}}},
    }});
    let page = json!({"reads": {"a": read, "b": read, "c": {"get": "/c", "take": {"n": "n"}}}});
    let answers = json!({"a": {"open": 0}, "b": {"open": 0}, "c": {"n": 1}});
    let index = with_files(
        |_| (),
        &[
            ("page.json", page),
            ("samples/a.json", json!([])),
            ("samples/b.json", json!([])),
            ("samples/c.json", json!({"n": 1})),
            ("samples/expect.json", answers),
        ],
    );
    let entry = &index.apps["notes"];
    assert!(entry.page_says.is_empty(), "{:?}", entry.page_says);
    let calls = &manifest_of(entry).unwrap()["calls"];
    let keyed =
        json!({"app": "notes", "secret": "key", "auth": {"kind": "header", "name": "x-api-key"}});
    assert_eq!(
        calls["services"],
        json!({"s0": keyed, "s1": {"app": "notes"}})
    );
    // A test for what is not there keeps its word.
    assert_eq!(
        calls["calls"]["b"]["take"]["open"]["where"],
        json!({"done": {"is": null}})
    );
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
        // The password of an assistant is one of later, and has its own test.
        let gives = needs::gives(offer).first();
        let gives = gives.filter(|_| offer != "assistants");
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
    assert_eq!(
        check(&at("folders/notes")).unwrap(),
        [
            "Notes is right",
            "The page of Notes, with the samples:",
            "  Notes",
            "    Late  1, and warns",
            "    - Buy salt",
        ]
    );
    // Whoever writes one wants its page too.
    let none = json!({"boards": [{"title": "Notes", "rows": "all.nothing"}]});
    let why = told(with_files(|_| (), &[("page.json", none)])).unwrap_err();
    assert!(why[0].contains("all.nothing"), "{why:?}");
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
