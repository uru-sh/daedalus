//! What a folder says becomes an option of a container, a line of a script, a
//! rule of the proxy, a name on the network. So here is a folder that uses every
//! word of the contract and is right, and each of its words in turn gets a value
//! that would be more than itself there.

mod kit;

use daedalus_folders::{From, Tree};
use kit::{app, own, read, said, with};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// What ends a word in a shell, a unit, a rule, a YAML or a file of variables.
const OUT: [&str; 8] = [
    "; touch /tmp/x",
    "$(id)",
    "`) || Host(`y",
    "\" y",
    "' y",
    "\ny: z",
    "%n ${X}",
    "/../../x",
];

/// Texts a person reads or the app gets as they are, quoted by whoever writes
/// them. They have one line.
const TEXTS: [&str; 17] = [
    "name",
    "about",
    "label",
    "ask",
    "optional",
    "title",
    "text",
    "default",
    "choices",
    "arguments",
    "environment",
    "is",
    "not",
    "count",
    "list",
    "fields",
    "where",
];

/// Every word at once, in the files of one folder.
fn every_word() -> Tree {
    let mut tree = kit::notes();
    let digest = format!("sha256:{}", "1".repeat(64));
    let build = json!({"linux-x64": {"digest": digest, "size": 5}});
    let image = |at: &str| json!({"kind": "image", "at": at});
    let app = json!({
        "version": 6, "id": "notes", "name": "Notes", "about": "Keeps notes.", "category": "work",
        "things": {
            "notes": {
                "from": image("docker.io/example/notes"), "with": ["db"],
                "source": {"kind": "github", "at": "example/notes", "tag": "v{version}"},
            },
            "db": {"from": image("docker.io/example/db"), "source": image("docker.io/example/db")},
        },
        "runs": {
            "notes": {
                "internet": true, "folders": {"data": "/data"}, "files": {"rules": "/etc/rules"},
                "environment": {"NOTES_URL": "http://localhost"}, "arguments": ["--serve"],
                "dependsOn": ["store"], "ready": {"port": 8080, "path": "/up"},
                "memoryMb": 128, "stopSeconds": 30,
            },
            "store": {"uses": "db", "internet": false, "when": "assistants",
                "files": {"plain": "/etc/plain"}, "folders": {"films": "/films"}},
        },
        "folders": {
            "data": {"keeps": "state", "uid": 70},
            "films": {"keeps": "library", "shared": "films", "part": "new", "readOnly": true},
        },
        "files": {"rules": {"from": "files/rules.txt"}, "plain": {"text": "one"}},
        "addresses": {
            "web": {
                "run": "notes", "port": 8080, "health": "/up", "signIn": "home",
                "signedInAs": {"header": "X-User", "claim": "email"},
                "open": {"paths": ["/a"], "prefixes": ["/b"], "headers": ["X-Key"]},
            },
            "one": {"run": "notes", "port": 1, "health": "/up", "signIn": "home",
                "signedInAs": {"header": "X-User", "user": "alice"}},
            "two": {"run": "notes", "port": 2, "health": "/up", "signIn": "home",
                "signedInAs": {"header": "X-User", "setting": "language"}},
            "game": {"run": "notes", "port": 3, "direct": "udp"},
        },
        "needs": {
            "metrics": {"optional": "No line.", "run": "notes", "port": 9, "path": "/metrics"},
            "assistants": {"optional": "No tools.", "about": "Reads notes.", "path": "/mcp"},
            "sign-in": {"callbacks": ["/back"], "logout": ["/out"], "launch": "/in"},
            "database": {"also": ["logs"], "extensions": ["vector"]},
            "dashboards": {"optional": "No board.", "show": ["files/board.json"]},
            "exit": {"runs": ["notes"]},
        },
        "offers": {"notes": {"run": "notes", "port": 8080, "key": "key"}},
        "secrets": {"key": {"ask": "A key.", "optional": true}},
        "settings": {"language": {"label": "Language", "default": "en", "choices": ["en"]}},
    });
    let test = |t: Value| json!({"count": "notes", "where": {"due": t}});
    let page = json!({
        "reads": {
            "stats": {"get": "/stats", "address": "web", "key": {"header": "X-Key", "secret": "key"},
                "take": {"version": "about.version"}},
            "all": {"get": "/all", "take": {
                "late": test(json!({"before": "today"})), "same": test(json!({"is": "x"})),
                "other": test(json!({"not": "x"})),
                "last": {"list": "notes", "fields": {"title": "title", "day": "due"}, "first": 1},
            }},
        },
        "runningVersion": "stats.version",
        "boards": [{"title": "Notes", "text": "Your notes.", "rows": "all.last", "front": true,
            "lines": [{"name": "Lengths", "rows": "all.last", "at": "day", "value": "title"}],
            "facts": [{"name": "Late", "value": "all.late", "warnAbove": 0, "unit": "bytes"}]}],
    });
    let versions = json!({"format": 1, "things": {
        "notes": {"version": "1.4.0", "builds": build, "from": "docker.io/example/notes:v1.4.0",
            "comesFrom": "1.0", "needs": ["convert"],
            "before": [{"version": "1.3", "builds": build}]}, "db": {"version": "17", "builds": build},
    }});
    let expect = json!({"today": "2026-12-28", "stats": {"version": "1.4.0"}, "all": {
        "late": 1, "same": 0, "other": 2, "last": [{"title": "Buy salt", "day": "2020-01-01"}],
    }});
    for (file, value) in [
        ("app.json", app),
        ("page.json", page),
        ("versions.json", versions),
        ("samples/expect.json", expect),
        ("files/board.json", json!({})),
    ] {
        tree.insert(file.into(), value.to_string().into());
    }
    tree
}

/// The page that is the app's own, in a frame.
fn framed() -> Tree {
    let mut tree = every_word();
    tree.retain(|file, _| !file.starts_with("samples/"));
    let page = json!({"own": "web", "path": "/admin"});
    tree.insert("page.json".into(), page.to_string().into());
    tree
}

/// Each text in `value` and each name of its maps, with `out` behind it, one at
/// a time: where it is, whether it is a name, and the whole of it then.
fn each(value: &Value, out: &str, at: &str, found: &mut Vec<(String, bool, Value)>) {
    let mut inside = Vec::new();
    match value {
        Value::String(text) => found.push((at.into(), false, format!("{text}{out}").into())),
        Value::Array(all) => {
            for (n, one) in all.iter().enumerate() {
                each(one, out, &format!("{at}/{n}"), &mut inside);
                for (at, name, changed) in inside.drain(..) {
                    let mut all = all.clone();
                    all[n] = changed;
                    found.push((at, name, all.into()));
                }
            }
        }
        Value::Object(all) => {
            for (word, one) in all {
                let at = format!("{at}/{word}");
                let mut renamed = all.clone();
                let moved = renamed.remove(word).unwrap();
                renamed.insert(format!("{word}{out}"), moved);
                found.push((at.clone(), true, renamed.into()));
                each(one, out, &at, &mut inside);
                for (at, name, changed) in inside.drain(..) {
                    let mut all = all.clone();
                    all.insert(word.clone(), changed);
                    found.push((at, name, all.into()));
                }
            }
        }
        _ => {}
    }
}

/// A text for people, and what is inside one.
fn is_text(at: &str, name: bool) -> bool {
    let mut words: Vec<&str> = at
        .split('/')
        .filter(|w| w.parse::<u32>().is_err())
        .collect();
    if name {
        // The name itself is not in it, only what it is a name in.
        words.pop();
        return matches!(words.last(), Some(&("fields" | "where")));
    }
    // What a value of a page is taken from is a way through an answer.
    let taken = words.len() == 5 && words[3] == "take";
    let mut around = words.iter().rev().take(2);
    // `where` and `environment` are maps of texts.
    taken || around.any(|w| TEXTS.contains(w)) && !at.ends_with("/before")
}

#[test]
fn no_word_is_more_than_itself() {
    let mut tried = 0;
    for tree in [every_word(), framed()] {
        assert_eq!(own(tree.clone()), Vec::<String>::new());
        for file in ["app.json", "page.json", "versions.json"] {
            let value: Value = serde_json::from_slice(&tree[file]).unwrap();
            for out in OUT {
                let mut changed = Vec::new();
                each(&value, out, "", &mut changed);
                for (at, name, value) in changed {
                    if is_text(&at, name) && (!out.contains('\n') || at.ends_with("/text")) {
                        continue;
                    }
                    let mut tree = tree.clone();
                    tree.insert(file.into(), value.to_string().into());
                    // The format of a version passes over a word it does not
                    // know (agent/pins/README.md). Then nothing of it is kept.
                    let kept = |tree| {
                        let read = read(From::Own, &[("notes", tree)]);
                        let versions = json!(read.apps["notes"].versions).to_string();
                        versions.contains(json!(out).as_str().unwrap())
                    };
                    let refused = !own(tree.clone()).is_empty();
                    assert!(
                        refused || file == "versions.json" && !kept(tree),
                        "{file} {at} (name: {name}) took {out:?}"
                    );
                    tried += 1;
                }
            }
        }
    }
    assert!(tried > 1000, "{tried}");
}

#[test]
fn a_text_has_nothing_unseen() {
    for out in ["\n--two", "\r", "\u{1b}[31m", "\0"] {
        for (at, value) in [
            ("/name", json!(format!("Notes{out}"))),
            (
                "/runs/notes/environment/NOTES_URL",
                json!(format!("x{out}")),
            ),
            ("/runs/notes/arguments", json!([format!("--one{out}")])),
            ("/settings/language/label", json!(format!("Language{out}"))),
        ] {
            let said = own(app(at, value));
            assert_eq!(said.len(), 1, "{at} {out:?}: {said:?}");
            assert!(said[0].contains("nobody can see"), "{said:?}");
        }
    }
}

/// No path leads out of where it is, wherever its two dots stand.
#[test]
fn no_place_leads_out_of_itself() {
    for (at, out) in [
        ("/runs/notes/folders/data", "/data/../etc"),
        ("/runs/notes/folders/data", "/.."),
        ("/runs/notes/folders/data", "/"),
        ("/runs/notes/folders/data", "//"),
        ("/runs/notes/folders/data", "data"),
        ("/runs/notes/files/rules", "/data/.."),
        ("/folders/films/part", "../x"),
        ("/folders/films/part", "/x"),
        ("/files/rules/from", "files/../app.json"),
        ("/addresses/web/health", "/up/../admin"),
        ("/addresses/web/health", "//example.org/up"),
        ("/needs/metrics/path", "/.."),
    ] {
        let said = own(with(every_word(), "app.json", at, json!(out)));
        assert_eq!(said.len(), 1, "{at} {out:?}: {said:?}");
    }
}

/// A folder's own name is one of these words too.
#[test]
fn a_folder_with_such_a_name_is_refused() {
    for out in OUT.iter().filter(|o| !o.contains('/')) {
        let name = format!("notes{out}");
        let tree = with(kit::notes(), "app.json", "/id", json!(name));
        assert!(
            !said(read(From::Own, &[(&name, tree)])).is_empty(),
            "{name:?}"
        );
    }
}

/// A new word of the contract is tried too: it is in `every_word`.
#[test]
fn every_word_is_here() {
    let mut here = BTreeSet::new();
    for tree in [every_word(), framed()] {
        for file in ["app.json", "page.json", "versions.json"] {
            words(&serde_json::from_slice(&tree[file]).unwrap(), &mut here);
        }
    }
    for file in ["app.rs", "page.rs", "take.rs", "versions.rs"] {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(file);
        let source = std::fs::read_to_string(source).unwrap();
        let mut renamed = "";
        for line in source.lines() {
            let field = line
                .strip_prefix("    pub ")
                .and_then(|l| l.split_once(": "));
            match field.filter(|(_, kind)| kind.ends_with(',')) {
                Some((word, _)) => {
                    let word = if renamed.is_empty() {
                        camel(word)
                    } else {
                        renamed.into()
                    };
                    assert!(here.contains(&word), "{file}: add \"{word}\" to every_word");
                    renamed = "";
                }
                None => {
                    if let Some((_, after)) = line.split_once("rename = \"") {
                        renamed = after.split('"').next().unwrap();
                    }
                }
            }
        }
    }
}

fn words(value: &Value, all: &mut BTreeSet<String>) {
    match value {
        Value::Array(inside) => inside.iter().for_each(|v| words(v, all)),
        Value::Object(inside) => {
            for (word, value) in inside {
                all.insert(word.clone());
                words(value, all);
            }
        }
        _ => {}
    }
}

fn camel(word: &str) -> String {
    let mut parts = word.split('_');
    let first = parts.next().unwrap().to_owned();
    parts.fold(first, |all, p| all + &p[..1].to_uppercase() + &p[1..])
}

/// What counts for the home's boards is asked at the same run whatever a person
/// answers, whether the need names it or it is the one with the page.
#[test]
fn metrics_are_not_of_a_run_that_an_answer_turns_off() {
    let loud = json!({"label": "Loud", "default": true});
    let count = json!({"uses": "notes", "internet": false, "when": "loud"});
    let need = json!({"optional": "No line.", "run": "count", "port": 9, "path": "/metrics"});
    let tree = with(
        app("/settings/loud", loud),
        "app.json",
        "/runs/count",
        count,
    );
    let tree = with(tree, "app.json", "/needs/metrics", need);
    let says = "notes/app.json, needs.metrics.run: this must be a run that no setting turns off";
    assert_eq!(own(tree.clone()), [says]);
    // The page's own run, when the need names none.
    let tree = with(
        tree,
        "app.json",
        "/needs/metrics",
        json!({"optional": "No line."}),
    );
    let tree = with(tree, "app.json", "/addresses/web/run", json!("count"));
    assert!(own(tree).iter().any(|s| s == says));
}
