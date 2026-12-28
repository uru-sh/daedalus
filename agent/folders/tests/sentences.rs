//! Every sentence, said by a folder that deserves it. The first ones are the
//! table of the contract, word for word.

use daedalus_folders::says::{self, Sentence};
use daedalus_folders::{home, From, Index, Root, Tree};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

const NOTES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../nix/tests/folders");

/// The files of the sample app, `app.json` and the others.
fn notes() -> Tree {
    let mut tree = Tree::new();
    for file in [
        "app.json",
        "icon.svg",
        "page.json",
        "files/rules.txt",
        "samples/stats.json",
        "samples/all.json",
        "samples/expect.json",
        "versions.json",
        "README.md",
    ] {
        let path = Path::new(NOTES).join("notes").join(file);
        tree.insert(file.into(), std::fs::read(path).unwrap());
    }
    tree
}

/// `tree` with the value at `path` of one of its files another one; null takes
/// it out.
fn with(mut tree: Tree, file: &str, path: &str, value: Value) -> Tree {
    let mut all: Value = serde_json::from_slice(&tree[file]).unwrap();
    let (parent, last) = path.rsplit_once('/').unwrap();
    let parent = all.pointer_mut(parent).unwrap().as_object_mut().unwrap();
    match value {
        Value::Null => parent.remove(last),
        value => parent.insert(last.into(), value),
    };
    tree.insert(file.into(), all.to_string().into());
    tree
}
fn app(path: &str, value: Value) -> Tree {
    with(notes(), "app.json", path, value)
}
fn file(name: &str, bytes: &[u8]) -> Tree {
    let mut tree = notes();
    tree.insert(name.into(), bytes.into());
    tree
}
fn without(name: &str) -> Tree {
    let mut tree = notes();
    tree.retain(|file, _| !file.starts_with(name));
    tree
}

fn read(from: From, folders: &[(&str, Tree)]) -> Index {
    let mut all = Tree::new();
    for (folder, tree) in folders {
        let files = tree.iter();
        all.extend(files.map(|(file, bytes)| (format!("{folder}/{file}"), bytes.clone())));
    }
    Root::packed(from, all).walk()
}
fn said(index: Index) -> Vec<String> {
    index.problems.into_iter().map(|p| p.says).collect()
}
fn own(tree: Tree) -> Vec<String> {
    said(read(From::Own, &[("notes", tree)]))
}

fn group() -> Tree {
    let mut tree = Tree::new();
    let group = json!({
        "version": 5, "id": "desk", "name": "Desk", "about": "What is on the desk.",
        "category": "work", "order": ["lamp", "notes"], "suggest": ["notes", "lamp"],
    });
    tree.insert("group.json".into(), group.to_string().into());
    tree.insert("icon.svg".into(), b"<svg/>".to_vec());
    for (name, bytes) in notes() {
        tree.insert(format!("notes/{name}"), bytes);
    }
    tree
}

/// The table: what is wrong, the folder that is, and all that is said of it.
fn cases() -> Vec<(&'static Sentence, Vec<String>, &'static str)> {
    let none = BTreeSet::new();
    let database = |offers: bool| {
        let mut index = vec![("notes", app("/needs/database", json!({})))];
        let mut other = with(notes(), "app.json", "/id", json!("postgres"));
        other = with(other, "app.json", "/name", json!("Postgres"));
        let offer = json!({"run": "notes", "port": 5432});
        other = with(other, "app.json", "/offers", json!({"database": offer}));
        if offers {
            index.push(("postgres", other));
        }
        read(From::Own, &index).unmet("notes", &none)
    };
    let whole = read(From::Own, &[("notes", notes())]);
    let env = |value: &str| app("/runs/notes/environment/DB", json!(value));
    vec![
        // ── the contract ──
        (says::NEWER, own(app("/version", json!(6))),
            "notes: made for a newer Daedalus (it uses version 6, this one reads up to 5). Update Daedalus, then look again"),
        (says::UNKNOWN_WORD, own(app("/runs/notes/enviroment", json!({"A": "b"}))),
            "notes/app.json, runs.notes: \"enviroment\" is not a word here. Did you mean \"environment\"?"),
        (says::UNKNOWN_FILE, own(file("start.sh", b"#!/bin/sh")),
            "notes: \"start.sh\" is not a file Daedalus reads. A folder cannot bring a program: put it in the container"),
        (says::OTHER_ID, own(app("/id", json!("memo"))),
            "notes: the folder is called notes and app.json says memo. Give both the same name"),
        (says::NO_PICTURE, own(without("icon.svg")),
            "notes: add icon.svg or icon.png"),
        (says::TAKEN, {
            let packed = |from| {
                let files = notes().into_iter();
                Root::packed(from, files.map(|(f, b)| (format!("notes/{f}"), b)).collect())
            };
            let index = daedalus_folders::walk(&[packed(From::Daedalus), packed(From::Own)]);
            assert_eq!(index.apps["notes"].from, From::Daedalus);
            said(index)
        }, "There is already an app called notes. Give this folder and its id another name, for example notes-2"),
        (says::UNMET, database(true),
            "Notes needs a database, and no app here offers one. Add Postgres, or another app that offers \"database\""),
        (says::UNMET, database(false),
            "Notes needs a database, and no app here offers one. Add an app that offers \"database\""),
        (says::NO_VERSION, vec![whole.apps["notes"].no_version()],
            "notes: nobody said which version works. Add versions.json, or choose one on its page"),
        (says::NOT_HERE, vec![home::not_here("Notes", "linux-arm64")],
            "Notes has no build for this computer (linux-arm64)"),
        (says::NOTHING, own(env("@need.database.url@")),
            "notes/app.json, runs.notes.environment.DB: @need.database.url@ is used, but needs has no \"database\""),
        (says::SAMPLE, own(with(notes(), "samples/expect.json", "/all/late", json!(2))),
            "notes/page.json, all.late: the sample gives 1, expect.json says 2"),
        (says::CODE, own(file("code/nix/module.nix", b"{ }")),
            "notes: \"code/\" is only for folders that come with Daedalus"),
        (says::GONE, vec![home::gone("Notes", Some(1_200_000_000))],
            "The folder of Notes is gone, so it was stopped. Its data is still here (1.2 GB). Put the folder back, or delete the data"),
        (says::GONE, vec![home::gone("Notes", None)],
            "The folder of Notes is gone, so it was stopped. Its data is still here. Put the folder back, or delete the data"),
        // ── the folder ──
        (says::NO_APP, own(without("app.json")),
            "notes: add app.json, which says what this app is"),
        (says::TOO_BIG, disk("big", |dir| {
            std::fs::write(dir.join("files/film"), vec![b'x'; 3 * 1024 * 1024]).unwrap();
        }), "notes: the folder is larger than 2 MB. Large files belong in the container"),
        (says::NOT_TEXT, own(file("README.md", b"\xff\xfe")),
            "notes/README.md: this file is not UTF-8 text"),
        (says::NOT_JSON, own(file("versions.json", b"{\"format\": 1,}")),
            "notes/versions.json: this is not JSON (trailing comma at line 1 column 14)"),
        (says::NOT_A_PICTURE, own(file("icon.svg", b"\x89PNG")),
            "notes/icon.svg: this is not the picture its name says"),
        (says::GROUP_IN_GROUP, {
            let mut tree = group();
            for (name, bytes) in group() {
                tree.insert(format!("shelf/{name}"), bytes);
            }
            said(read(From::Own, &[("desk", tree)]))
        }, "shelf: a group cannot hold another group. Put this folder beside it"),
        // ── any word ──
        (says::TWICE, own(file("versions.json", br#"{"format": 1, "f\u006frmat": 1, "things": {}}"#)),
            "notes/versions.json: \"format\" is said twice"),
        (says::MISSING, own(app("/addresses/web/run", Value::Null)),
            "notes/app.json, addresses.web: \"run\" is missing"),
        (says::MISSING, own(app("/addresses/web/signIn", Value::Null)),
            "notes/app.json, addresses.web: \"signIn\" is missing"),
        (says::MISSING, own(without("samples/stats.json")),
            "notes/page.json, reads: \"samples/stats.json\" is missing"),
        (says::NOT_A, own(app("/addresses/web/port", json!("8080"))),
            "notes/app.json, addresses.web.port: this must be a port, from 1 to 65535"),
        (says::NOT_A, own(app("/addresses/web/port", json!(0))),
            "notes/app.json, addresses.web.port: this must be a port, from 1 to 65535"),
        (says::NOT_A, own(app("/things/notes/from/at", json!("docker.io/example/notes:1.4"))),
            "notes/app.json, things.notes.from.at: this must be a whole image name without a version, like docker.io/library/redis"),
        (says::NOT_A, own(app("/runs/notes/stopSeconds", json!(500))),
            "notes/app.json, runs.notes.stopSeconds: this must be 120 at most"),
        (says::NOT_ONE_OF, own(app("/category", json!("houshold"))),
            "notes/app.json, category: \"houshold\" is not one of media, household, health, games, ai, messages, work, network, system. Did you mean \"household\"?"),
        (says::BAD_ID, own(app("/secrets/The_Key", json!({}))),
            "notes/app.json, secrets: \"The_Key\" cannot be an id. Use small letters, digits and \"-\", a letter first, 40 at most"),
        (says::NO_SUCH, own(app("/addresses/web/run", json!("server"))),
            "notes/app.json, addresses.web.run: runs has no \"server\""),
        (says::NO_SUCH, own(with(notes(), "page.json", "/runningVersion", json!("stats.name"))),
            "notes/page.json, runningVersion: reads has no \"stats.name\""),
        (says::UNUSED, own(app("/folders/old", json!({"keeps": "cache"}))),
            "notes/app.json, folders.old: nothing uses it. Take it away, or say which run does"),
        (says::TOGETHER, own(app("/files/rules/text", json!("one"))),
            "notes/app.json, files.rules: \"text\" and \"from\" do not go together"),
        (says::BEFORE_ITSELF, own(app("/runs/notes/dependsOn", json!(["notes"]))),
            "notes/app.json, runs.notes.dependsOn: it waits for itself"),
        // ── names ──
        (says::NO_SUCH_NAME, own(env("@app.ulr@")),
            "notes/app.json, runs.notes.environment.DB: @app.ulr@ is not a name here. Did you mean \"app.url\"?"),
        (says::CAN_BE_OFF, own({
            let tree = app("/secrets/key", json!({"ask": "A key.", "optional": true}));
            with(tree, "app.json", "/files/rules", json!({"text": "@secret.key@"}))
        }), "notes/app.json, files.rules.text: @secret.key@ can be missing, and a file is whole or it is wrong. Use it in a variable"),
        (says::NO_NAMES, own(app("/runs/notes/arguments", json!(["@app.url@"]))),
            "notes/app.json, runs.notes.arguments: @app.url@ is a name, and only a variable or a file can hold one"),
    ]
}

/// The sample on a disk, after `change`, read from there.
fn disk(name: &str, change: impl Fn(&Path)) -> Vec<String> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("folders-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("notes");
    for (file, bytes) in notes() {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    change(&dir);
    said(Root::on_disk(From::Own, &root).walk())
}

#[test]
fn every_sentence_is_said_word_for_word() {
    let mut met = BTreeSet::new();
    for (sentence, got, wanted) in cases() {
        assert_eq!(got, [wanted], "{}", sentence.what);
        met.insert(sentence.what);
    }
    // These need a disk that has links and permissions.
    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let link = disk("link", |dir| {
            symlink("/etc/passwd", dir.join("files/users")).unwrap();
        });
        assert_eq!(link, ["notes: \"files/users\" is a link to somewhere else. Put the file itself in the folder"]);
        let whole = disk("linked", |dir| {
            std::fs::rename(dir, dir.with_file_name(".elsewhere")).unwrap();
            symlink(dir.with_file_name(".elsewhere"), dir).unwrap();
        });
        assert_eq!(
            whole,
            ["notes: \"notes\" is a link to somewhere else. Put the file itself in the folder"]
        );
        let shut = disk("shut", |dir| {
            let mode = std::fs::Permissions::from_mode(0o0);
            std::fs::set_permissions(dir.join("README.md"), mode).unwrap();
        });
        // Root reads everything, and tests run as root in a container.
        let why = "notes: \"README.md\" cannot be read (permission denied)";
        assert!(shut.is_empty() || shut == [why], "{shut:?}");
        met.extend([says::LINK.what, says::UNREADABLE.what]);
        let all: BTreeSet<_> = says::ALL.iter().map(|s| s.what).collect();
        assert_eq!(met, all, "a sentence no folder here deserves");
    }
}

/// All at once, and in all files.
#[test]
fn every_mistake_is_told_at_once() {
    let mut tree = app("/runs/notes/enviroment", json!({}));
    for (path, value) in [
        ("/abuot", json!("x")),
        ("/addresses/web/port", json!("8080")),
        ("/things/notes/data", json!("maybe")),
        ("/name", Value::Null),
    ] {
        tree = with(tree, "app.json", path, value);
    }
    tree.insert("run.py".into(), Vec::new());
    tree.remove("icon.svg");
    let mut got = own(tree);
    got.sort();
    assert_eq!(
        got,
        [
            "notes/app.json, addresses.web.port: this must be a port, from 1 to 65535",
            "notes/app.json, runs.notes: \"enviroment\" is not a word here. Did you mean \"environment\"?",
            "notes/app.json, things.notes.data: \"maybe\" is not one of none, same, one-way.",
            "notes/app.json: \"abuot\" is not a word here. Did you mean \"about\"?",
            "notes/app.json: \"name\" is missing",
            "notes: \"run.py\" is not a file Daedalus reads. A folder cannot bring a program: put it in the container",
            "notes: add icon.svg or icon.png",
        ]
    );
}

/// A wrong folder between two right ones is only its own sentence.
#[test]
fn one_folder_never_stops_another() {
    let named = |id: &str| with(notes(), "app.json", "/id", json!(id));
    let mut broken = named("b");
    broken.insert("app.json".into(), b"{".to_vec());
    let index = read(
        From::Own,
        &[("a", named("a")), ("b", broken), ("c", named("c"))],
    );
    assert_eq!(index.apps.keys().collect::<Vec<_>>(), ["a", "c"]);
    assert!(index.problems.iter().all(|p| p.folder == "b"));
    assert_eq!(index.problems.len(), 1, "{:?}", index.problems);
}

/// `order` names a lamp nobody has, and does not name a folder that is there.
#[test]
fn a_group_is_one_level_and_skips_what_is_not_there() {
    let mut tree = group();
    let mut pens = with(notes(), "app.json", "/id", json!("pens"));
    pens.remove("icon.svg");
    pens.insert("icon.png".into(), b"\x89PNG\r\n\x1a\n".to_vec());
    for (name, bytes) in pens {
        tree.insert(format!("pens/{name}"), bytes);
    }
    let index = read(From::Own, &[("desk", tree.clone())]);
    assert_eq!(index.problems, []);
    let desk = &index.groups["desk"];
    assert_eq!(desk.group.order, ["notes", "pens"]);
    assert_eq!(desk.group.suggest, ["notes"]);
    assert_eq!(index.apps["pens"].group.as_deref(), Some("desk"));
    assert_eq!(index.apps["pens"].folder, "desk/pens");
    assert_eq!(index.apps["pens"].icon, "icon.png");
    // An app is complete without its group, so a wrong group stops none.
    tree.remove("icon.svg");
    let index = read(From::Own, &[("desk", tree)]);
    assert_eq!(index.apps.len(), 2);
    assert_eq!(said(index), ["desk: add icon.svg or icon.png"]);
}

/// The folders of this repository: `code/` is ours to bring, and the ones with
/// the old file wait for their turn.
#[test]
fn the_catalog_is_whole() {
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../nix/modules");
    let index = Root::on_disk(From::Daedalus, &catalog).walk();
    assert_eq!(index.problems, []);
    let has = |file: &str| -> BTreeSet<String> {
        let all = std::fs::read_dir(&catalog).unwrap().flatten();
        let all = all.filter(|d| d.path().join(file).exists());
        all.map(|d| d.file_name().into_string().unwrap()).collect()
    };
    let alone: BTreeSet<_> = index
        .apps
        .values()
        .filter(|a| a.group.is_none())
        .collect_ids();
    assert_eq!(alone, has("app.json"));
    let both: Vec<_> = has("app.json")
        .intersection(&has("module.json"))
        .cloned()
        .collect();
    assert!(both.is_empty(), "a folder is of one reader, never both");
}

trait Ids {
    fn collect_ids(self) -> BTreeSet<String>;
}
impl<'a, I: Iterator<Item = &'a daedalus_folders::Entry>> Ids for I {
    fn collect_ids(self) -> BTreeSet<String> {
        self.map(|a| a.app.id.clone()).collect()
    }
}

/// On a disk and packed into the program, a folder is the same.
#[test]
fn the_sample_is_whole_from_a_disk_and_packed() {
    let disk = Root::on_disk(From::Own, Path::new(NOTES)).walk();
    let packed = read(From::Own, &[("notes", notes())]);
    assert_eq!(disk.problems, []);
    let json = |i: &Index| serde_json::to_value(i).unwrap();
    assert_eq!(json(&disk), json(&packed));
    let notes = &json(&disk)["apps"]["notes"];
    assert_eq!(notes["from"], "own");
    assert_eq!(
        notes["files"],
        json!({"files/rules.txt": "The time zone is @home.timezone@.\n"})
    );
    let one = Root::of(From::Own, &Path::new(NOTES).join("notes")).walk();
    assert_eq!(json(&one), json(&disk));
}

/// What we know of an app is for whoever works on it: the index is the same
/// with it and without, for an app and for a group.
#[test]
fn what_we_know_of_it_is_accepted_and_handed_to_nobody() {
    let group = json!({
        "version": 5, "id": "desk", "name": "Desk", "about": "What is on a desk.",
        "category": "work", "order": ["notes"],
    });
    let mut desk = Tree::new();
    desk.insert("group.json".into(), group.to_string().into());
    desk.insert("icon.svg".into(), notes()["icon.svg"].clone());
    for (name, file) in notes() {
        desk.insert(format!("notes/{name}"), file);
    }
    for (folder, plain, places) in [
        ("notes", notes(), &["AGENTS.md"][..]),
        ("desk", desk, &["AGENTS.md", "notes/AGENTS.md"][..]),
    ] {
        let mut known = plain.clone();
        for place in places {
            known.insert(place.to_string(), b"It loses its list. \xff".to_vec());
        }
        let (plain, known) = (
            read(From::Daedalus, &[(folder, plain)]),
            read(From::Daedalus, &[(folder, known)]),
        );
        assert_eq!(known.problems, []);
        let json = |i: &Index| serde_json::to_value(i).unwrap();
        assert_eq!(json(&known), json(&plain));
        assert!(!json(&known).to_string().contains("AGENTS"));
    }
}

#[test]
fn today_is_a_day() {
    let today = daedalus_folders::page::today();
    assert_eq!(today.len(), 10);
    assert!(
        ("2026-01-01".."2100-01-01").contains(&today.as_str()),
        "{today}"
    );
}
