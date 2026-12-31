//! Every sentence, said by a folder that deserves it. The first ones are the
//! table of the contract, word for word.

mod kit;
mod whose;

use daedalus_folders::says::{self, Sentence};
use daedalus_folders::{home, From, Index, Root, Tree};
use kit::{app, notes, own, read, said, with, NOTES};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use whose::home_with;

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

fn version(path: &str, value: Value) -> Tree {
    with(
        notes(),
        "versions.json",
        &format!("/things/notes{path}"),
        value,
    )
}

/// What the versions say beside the word that is wrong: the format of a
/// version is not the folder's (agent/pins/README.md).
#[test]
fn a_version_is_a_pin() {
    let read = |tree| {
        read(From::Own, &[("notes", tree)])
            .apps
            .remove("notes")
            .unwrap()
    };
    let first = |tree| {
        let versions = read(tree).versions.unwrap();
        let image = versions.images("linux-x64").next();
        image.map(|(_, image)| image)
    };
    let digest = "1".repeat(64);
    let of = |tag: &str| Some(format!("docker.io/example/notes:{tag}@sha256:{digest}"));
    assert_eq!(first(notes()), of("1.4.0"));
    assert_eq!(first(version("/version", json!("1.4.0+2"))), of("1.4.0"));
    let tag = json!("docker.io/example/notes:v1.4.0-slim");
    assert_eq!(first(version("/from", tag)), of("v1.4.0-slim"));
    // A word from after this Daedalus is passed over, unless the version says
    // that it cannot do without; then the one before it is the one.
    assert_eq!(first(version("/colour", json!("red"))), of("1.4.0"));
    let builds = json!({"linux-x64": {"digest": format!("sha256:{digest}"), "size": 5}});
    let mut tree = version("/needs", json!(["convert"]));
    assert_eq!(first(tree.clone()), None);
    let before = json!([{"version": "1.3", "builds": builds}]);
    tree = with(tree, "versions.json", "/things/notes/before", before);
    assert_eq!(first(tree), of("1.3"));
}

fn packed(from: From, tree: Tree) -> Root {
    let files = tree.into_iter();
    Root::packed(
        from,
        files.map(|(f, b)| (format!("notes/{f}"), b)).collect(),
    )
}

fn group() -> Tree {
    let mut tree = Tree::new();
    let group = json!({
        "version": 6, "id": "desk", "name": "Desk", "about": "What is on the desk.",
        "category": "work", "order": ["lamp", "notes"], "suggest": ["notes", "lamp"],
    });
    tree.insert("group.json".into(), group.to_string().into());
    tree.insert("icon.svg".into(), b"<svg/>".to_vec());
    for (name, bytes) in notes() {
        tree.insert(format!("notes/{name}"), bytes);
    }
    tree
}

/// What a home does not do yet of an app without a page of its own.
fn plain(mut tree: Tree) -> Vec<String> {
    tree.retain(|f, _| f != "page.json" && !f.starts_with("samples/"));
    read(From::Own, &[("notes", tree)]).apps["notes"].not_yet()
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
        (says::NEWER, own(app("/version", json!(7))),
            "notes: made for a newer Daedalus (it uses version 7, this one reads up to 6). Update Daedalus, then look again"),
        (says::UNKNOWN_WORD, own(app("/runs/notes/enviroment", json!({"A": "b"}))),
            "notes/app.json, runs.notes: \"enviroment\" is not a word here. Did you mean \"environment\"?"),
        (says::UNKNOWN_FILE, own(file("start.sh", b"#!/bin/sh")),
            "notes: \"start.sh\" is not a file Daedalus reads. A folder cannot bring a program: put it in the container"),
        (says::OTHER_ID, own(app("/id", json!("memo"))),
            "notes: the folder is called notes and app.json says memo. Give both the same name"),
        (says::NO_PICTURE, own(without("icon.svg")),
            "notes: add icon.svg or icon.png"),
        (says::TAKEN, {
            let index = daedalus_folders::walk(&[packed(From::Daedalus, notes()), packed(From::Own, notes())]);
            assert_eq!(index.apps["notes"].from, From::Daedalus);
            said(index)
        }, "There is already an app called notes. Give this folder and its id another name, for example notes-2"),
        (says::WAITS, {
            let notes = || ("notes", notes());
            said(home_with(notes(), &[notes()], &[("notes", From::Own)]))
        }, "Daedalus has an app called notes too, and in this home the name notes was yours first. Yours stays as it is, and ours waits"),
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
        (says::GONE, vec![home::gone("Notes")],
            "The folder of Notes is gone, so it was stopped. Its data is still here. Put the folder back, or delete the data"),
        // ── a version that works ──
        (says::NOT_A, own(version("/version", json!("v1.4.0"))),
            "notes/versions.json, things.notes.version: this must be a version like 1.4.0, which starts with a digit"),
        (says::NOT_A, own(version("/comesFrom", json!("old"))),
            "notes/versions.json, things.notes.comesFrom: this must be a version like 1.4.0, which starts with a digit"),
        (says::NOT_A, own(version("/from", json!("docker.io/example/other:1.4.0"))),
            "notes/versions.json, things.notes.from: this must be docker.io/example/notes and its tag, like docker.io/example/notes:1.4.0"),
        (says::NOT_A, own(version("/needs", json!(["Two words"]))),
            "notes/versions.json, things.notes.needs: this must be words like convert or linux-2"),
        (says::NOT_A, own(version("/builds/linux-x64/digest", json!("sha256:12"))),
            "notes/versions.json, things.notes.builds.linux-x64.digest: this must be sha256: and 64 letters and digits"),
        (says::NOT_A, own(version("/builds/linux-x64/size", json!(0))),
            "notes/versions.json, things.notes.builds.linux-x64.size: this must be what is downloaded for it, in bytes"),
        (says::MISSING, own(version("/builds/linux-x64/size", Value::Null)),
            "notes/versions.json, things.notes: \"size\" is missing"),
        (says::NOT_ONE_OF, own(version("/builds/linux-x86", json!({"digest": format!("sha256:{}", "1".repeat(64)), "size": 5}))),
            "notes/versions.json, things.notes.builds: \"linux-x86\" is not one of linux-x64, linux-arm64. Did you mean \"linux-x64\"?"),
        (says::NO_SUCH, own(with(notes(), "versions.json", "/things/clock", json!({"version": "1", "builds": {}}))),
            "notes/versions.json, things: app.json, things, has no \"clock\""),
        (says::NOT_A, own(with(notes(), "versions.json", "/format", json!(2))),
            "notes/versions.json, format: this must be 1"),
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
        (says::NOT_A_PICTURE, own(file("icon.dots.txt", b"##.#\n....\n")),
            "notes/icon.dots.txt: this is not the picture its name says"),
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
            "notes/app.json, secrets: \"The_Key\" cannot be an id. Use small letters, digits and \"-\", a letter first, no \"-\" last, 40 at most"),
        (says::BAD_ID, own(app("/secrets/key-", json!({}))),
            "notes/app.json, secrets: \"key-\" cannot be an id. Use small letters, digits and \"-\", a letter first, no \"-\" last, 40 at most"),
        (says::MEETS, {
            // `notes` has a part `db`, and beside it is an app `notes-db`.
            let mut db = with(notes(), "app.json", "/id", json!("notes-db"));
            db = with(db, "app.json", "/name", json!("Notes db"));
            said(read(From::Own, &[("notes", with_part("db")), ("notes-db", db)]))
        }, "notes-db: the name notes-db is already taken by a part of notes. Give one of the two another name"),
        (says::CORE, {
            let id = with(notes(), "app.json", "/id", json!("settings"));
            said(read(From::Own, &[("settings", id)]))
        }, "settings: Daedalus itself uses the name settings. Give this folder and its id another name, for example settings-2"),
        (says::NOT_HELD, read(From::Own, &[("notes", app("/runs/notes/internet", json!(false)))])
            .apps["notes"].not_held("This home"),
            "Notes says it needs no internet. This home does not hold it back yet"),
        (says::NOT_DRAWN, {
            let mut tree = without("samples/");
            tree.insert("page.json".into(), br#"{"own": "web"}"#.to_vec());
            read(From::Own, &[("notes", tree)]).apps["notes"].not_yet()
        },
            "Notes brings a page.json. This home does not draw it yet, and shows the page every app has"),
        (says::NOT_GIVEN, plain(app("/needs/graphics", json!({"runs": ["notes"], "optional": "Pictures take longer."}))),
            "Notes asks for a graphics chip. This home cannot give it yet. Pictures take longer"),
        (says::NOT_A, own(app("/addresses/web/open", json!({"headers": ["Accept"]}))),
            "notes/app.json, addresses.web.open.headers: this must be headers that carry a key and say so, like X-Api-Key or Authorization"),
        (says::TOO_MANY, disk("many", |dir| {
            for n in notes().len()..501 {
                std::fs::write(dir.join(format!("files/{n}")), "").unwrap();
            }
        }), "notes: the folder has more than 500 files, or folders more than 8 deep. They belong in the container"),
        (says::TOO_MANY, disk("deep", |dir| {
            std::fs::create_dir_all(dir.join("files/2/3/4/5/6/7/8/9")).unwrap();
        }), "notes: the folder has more than 500 files, or folders more than 8 deep. They belong in the container"),
        (says::FILE_NAME, own(file("files/two words", b"")),
            "notes: \"files/two words\" cannot be the name of a file. Use letters, digits, \".\", \"_\" and \"-\""),
        (says::UNSEEN, own(app("/about", json!("One\nTwo"))),
            "notes/app.json, about: there is a line break in it, or a character nobody can see. Take it out"),
        (says::MISSING, own(app("/runs/notes/internet", Value::Null)),
            "notes/app.json, runs.notes: \"internet\" is missing"),
        (says::MISSING, own(with(notes(), "samples/expect.json", "/today", Value::Null)),
            "notes/samples/expect.json: \"today\" is missing"),
        (says::NOT_A, own(with(notes(), "samples/expect.json", "/today", json!("2026-13-01"))),
            "notes/samples/expect.json, today: this must be a day like 2026-12-28"),
        (says::NOT_A, own(app("/folders/data/uid", json!(70000))),
            "notes/app.json, folders.data.uid: this must be a whole number, 65535 at most"),
        (says::NOT_A, own(app("/runs/notes/when", json!("language"))), "notes/app.json, runs.notes.when: this must be an optional need, or a setting of yes or no"),
        (says::NOT_A, own(with(with(app("/settings/loud", json!({"label": "Loud", "default": true})), "app.json", "/runs/notes/when", json!("loud")), "app.json", "/needs", Value::Null)),
            "notes/app.json, addresses.web.run: this must be a run that no setting turns off"),
        (says::TWO_OF_ONE_ID, own(app("/settings/metrics", json!({"label": "Count", "default": true}))),
            "notes/app.json: \"metrics\" is both a need and a setting. Give one of the two another id"),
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

/// The sample with a second thing and a second container, both called `part`.
fn with_part(part: &str) -> Tree {
    let mut tree = notes();
    let all: Value = serde_json::from_slice(&tree["app.json"]).unwrap();
    let mut run = all["runs"]["notes"].clone();
    run.as_object_mut().unwrap().remove("environment");
    for (at, value) in [("things", all["things"]["notes"].clone()), ("runs", run)] {
        tree = with(tree, "app.json", &format!("/{at}/{part}"), value);
    }
    tree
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
        met.extend([
            says::LINK.what,
            says::UNREADABLE.what,
            // `twenty_mistakes_are_enough` has it.
            says::MORE.what,
        ]);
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
            "notes/app.json, things.notes: \"data\" is not a word here.",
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

/// Twenty, and then that there are more: a broken file is not a book.
#[test]
fn twenty_mistakes_are_enough() {
    let mut tree = notes();
    for n in 0..200 {
        tree = with(tree, "app.json", &format!("/word{n}"), json!(1));
    }
    let got = own(tree);
    assert_eq!(got.len(), 21);
    assert_eq!(got[20], "notes: and more. Put these right first");
}

/// A wrong folder is still the one of its name: another app with that name does
/// not come in its place, with this one's data.
#[test]
fn a_wrong_folder_keeps_its_name() {
    let broken = {
        let mut tree = notes();
        tree.insert("app.json".into(), b"{".to_vec());
        tree
    };
    let index = daedalus_folders::walk(&[packed(From::Own, broken), packed(From::Own, notes())]);
    assert!(index.apps.is_empty());
    let taken = "There is already an app called notes. Give this folder and its id another name, for example notes-2";
    assert_eq!(index.problems.last().unwrap().says, taken);
}

/// Two folders never share the name of a container, a version or a secret, and
/// none is called like a part of the home itself.
#[test]
fn names_that_meet_are_told_before_anything_is_built() {
    let named = |id: &str| with(notes(), "app.json", "/id", json!(id));
    let secret = |tree, own: &str| with(tree, "app.json", &format!("/secrets/{own}"), json!({}));
    let two = |a: (&str, Tree), b: (&str, Tree)| said(read(From::Own, &[a, b]));
    assert_eq!(
        two(("notes", secret(notes(), "a-b")), ("notes-a", secret(named("notes-a"), "b"))),
        ["notes-a: the name notes-a-b is already taken by a secret of notes. Give one of the two another name"]
    );
    // The same word for a secret of one and a container of the other is none.
    assert!(two(
        ("notes", secret(notes(), "db")),
        ("notes-db", named("notes-db"))
    )
    .is_empty());
    for id in ["builds", "settings", "sign-in"] {
        let got = said(read(From::Own, &[(id, named(id))]));
        assert!(
            got.iter()
                .any(|s| s.contains("Daedalus itself uses the name")),
            "{id}: {got:?}"
        );
    }
}

/// What browsers send by themselves opens no door: everybody has it.
#[test]
fn only_a_header_with_a_key_opens() {
    let opens = |name: &str| {
        let open = app("/addresses/web/open", json!({"headers": [name]}));
        own(open).is_empty()
    };
    for name in [
        "X-Api-Key",
        "NOTES-API-KEY",
        "Authorization",
        "X-Gotify-Key",
        "X-Auth-Token",
        "X-ApiKey",
    ] {
        assert!(opens(name), "{name}");
    }
    for name in [
        "Accept",
        "Accept-Encoding",
        "Accept-Language",
        "Cache-Control",
        "Connection",
        "Cookie",
        "DNT",
        "Host",
        "If-None-Match",
        "Origin",
        "Pragma",
        "Priority",
        "Range",
        "Referer",
        "TE",
        "Upgrade",
        "Upgrade-Insecure-Requests",
        "User-Agent",
        "Sec-Fetch-Mode",
        "Sec-CH-UA",
        "Sec-WebSocket-Key",
        "X-Forwarded-For",
        "X-Real-Ip",
        "X-Requested-With",
        "Key: x",
    ] {
        assert!(!opens(name), "{name}");
    }
}

#[test]
fn five_hundred_files_are_still_a_folder() {
    let got = disk("full", |dir| {
        for n in notes().len()..500 {
            std::fs::write(dir.join(format!("files/{n}")), "").unwrap();
        }
    });
    assert_eq!(got, [""; 0]);
}

/// What the reader before this one reads has its names too (17.10).
#[test]
fn a_folder_with_the_old_file_keeps_its_names() {
    let old = json!({
        "runs": {"cellar": {}, "db": {}}, "components": {"x": {"pin": "cork"}},
        "faces": {"pages": {"wine": {"category": "home"}, "beer": {"category": "ai"}}},
        "updates": {"releases": {"corks-mcp": {"repo": "example/corks"}}},
    });
    let mut files = Tree::from([("cellar/module.json".into(), old.to_string().into())]);
    // `beer` is a page too, and of another place in the menu.
    for id in ["beer", "cellar-db", "cork", "corks-mcp", "wine"] {
        for (name, bytes) in with(notes(), "app.json", "/id", json!(id)) {
            files.insert(format!("{id}/{name}"), bytes);
        }
    }
    assert_eq!(
        said(Root::packed(From::Own, files).walk()),
        [
            "cellar-db: the name cellar-db is already taken by a part of cellar. Give one of the two another name",
            "cork: the name cork is already taken by a part of cellar. Give one of the two another name",
            "corks-mcp: the name corks-mcp is already taken by a part of cellar. Give one of the two another name",
            "wine: the name wine is already taken by a page of cellar. Give one of the two another name",
        ]
    );
}

/// A group has one size, whatever it is cut into.
#[test]
fn a_group_is_as_large_as_a_folder() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("folders-shelf");
    let _ = std::fs::remove_dir_all(&root);
    for (name, bytes) in group() {
        let path = root.join("desk").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let index = Root::on_disk(From::Own, &root).walk();
    assert_eq!(index.problems, []);
    assert_eq!(index.apps["notes"].group.as_deref(), Some("desk"));
    for part in ["one", "two", "three"] {
        std::fs::write(root.join("desk").join(part), vec![b'x'; 1024 * 1024]).unwrap();
    }
    let got = said(Root::on_disk(From::Own, &root).walk());
    assert_eq!(
        got,
        ["desk: the folder is larger than 2 MB. Large files belong in the container"]
    );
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
        "version": 6, "id": "desk", "name": "Desk", "about": "What is on a desk.",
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

/// What is wrong with a page takes away only its boards. The app is whole, and
/// says it where the boards would be.
#[test]
fn a_wrong_page_costs_the_page() {
    let page = |path: &str, value: Value| with(notes(), "page.json", path, value);
    let many = |what: Value, n: usize| json!(vec![what; n]);
    let reads = |n: usize| -> Value {
        let read = json!({"get": "/a", "take": {"a": "a"}});
        (0..n).map(|i| (format!("r{i}"), read.clone())).collect()
    };
    let long = |n: usize| json!([{"title": "é".repeat(n)}]);
    let board = |board: Value| page("/boards", json!([board]));
    let fact = json!({"name": "Late", "value": "all.late"});
    let line = |at: &str, value: &str| json!({"title": "A", "lines": [{"name": "B", "rows": "all.last", "at": at, "value": value}]});
    let empty = |n| {
        file(
            "page.json",
            json!({ "reads": reads(n) }).to_string().as_bytes(),
        )
    };
    let list = |first: u32| json!({"list": "notes", "fields": {"title": "title"}, "first": first});
    let named = |what: Value, n: usize| -> Value {
        (0..n).map(|i| (format!("n{i}"), what.clone())).collect()
    };
    let lines = many(line("title", "title")["lines"][0].clone(), 5);
    for (tree, wanted) in [
        (file("page.json", b"{"), "this is not JSON"),
        (
            page("/reads/all/take", named(json!("a"), 17)),
            "reads.all.take: this must be 16 at most",
        ),
        (
            page(
                "/reads/all/take/last",
                json!({"list": "notes", "fields": named(json!("a"), 9)}),
            ),
            "8 fields at most",
        ),
        (
            page(
                "/reads/all/take/last",
                json!({"count": "notes", "where": named(json!({"is": 1}), 5)}),
            ),
            "4 tests at most",
        ),
        (
            board(json!({"title": "A", "lines": lines})),
            "4 lines at most",
        ),
        (
            page("/colour", json!("red")),
            "\"colour\" is not a word here",
        ),
        (without("samples/"), "\"samples/all.json\" is missing"),
        (
            file("samples/more.json", b"{}"),
            "\"samples/more.json\" is not a file",
        ),
        (empty(9), "reads: this must be 8 at most"),
        (
            page("/boards", many(json!({"title": "A"}), 9)),
            "boards: this must be 8 at most",
        ),
        (page("/boards", long(61)), "60 letters in a text at most"),
        (
            board(json!({"title": "A", "text": "é".repeat(301)})),
            "300 letters in a text at most",
        ),
        (board(json!({"title": " "})), "a text that says something"),
        (
            board(json!({"title": "A", "facts": many(fact, 13)})),
            "12 facts at most",
        ),
        (
            page("/reads/all/take/last", list(201)),
            "of the first 200 at most",
        ),
        (
            page("/reads/all/take/last", list(0)),
            "of the first 200 at most",
        ),
        (
            page("/reads/all/get", json!(format!("/{}", "a".repeat(500)))),
            "500 letters at most",
        ),
        (page("/reads/all/take", json!({})), "at least one value"),
        // One that says who somebody is would open the app as them.
        (
            page(
                "/reads/all/key",
                json!({"header": "Remote-User", "secret": "key"}),
            ),
            "not one a sign-in sets",
        ),
        (
            page(
                "/reads/all/key",
                json!({"header": "Cookie", "secret": "key"}),
            ),
            "not one a sign-in sets",
        ),
        // What stands where it cannot.
        (
            board(json!({"title": "A", "rows": "all.late"})),
            "a list with fields",
        ),
        (
            board(json!({"title": "A", "facts": [{"name": "B", "value": "all.last"}]})),
            "one value, and it is a list",
        ),
        (board(line("day", "title")), "fields has no \"day\""),
        (board(line("title", "size")), "fields has no \"size\""),
    ] {
        let index = read(From::Own, &[("notes", tree)]);
        assert_eq!(index.problems, [], "{wanted}");
        let notes = &index.apps["notes"];
        assert!(notes.page.is_none() && notes.shown.is_none(), "{wanted}");
        let said = &notes.page_says;
        assert!(
            said.iter().any(|s| s.contains(wanted)),
            "{wanted}: {said:?}"
        );
        assert!(said.iter().all(|s| notes.not_yet().contains(s)));
    }
    assert!(!said(read(From::Own, &[("notes", empty(8))]))
        .iter()
        .any(|s| s.contains("at most")));
    // A folder that is wrong too says all of it at once.
    let both = with(
        page("/colour", json!("red")),
        "app.json",
        "/hue",
        json!("red"),
    );
    let index = read(From::Own, &[("notes", both)]);
    assert!(index.apps.is_empty());
    assert_eq!(index.problems.len(), 2);
}
