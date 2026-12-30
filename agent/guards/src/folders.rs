//! How far each app is from being one folder: which files outside
//! `nix/modules/<id>/` name it. Dropping a folder in must be enough, and
//! taking it out must leave nothing.
//!
//! The apps are the folders. An app's names are its id, the name people see
//! and the containers it runs, all from its app.json or module.json, less the words that
//! are what an app does for others (`database`, `films`). `open-webui` is also
//! `open_webui`, `openWebui` and `Open WebUI`, whole or as one word of a longer
//! name. A file's path counts too, once: `icon-seerr.svg` is Seerr's.
//!
//! Read is code and data; for an app with an app.json, comments and documents
//! too. Not read: lock files, what is generated, and the answers that tests
//! recorded.

use std::collections::{BTreeMap, BTreeSet};

use regex_automata::meta::Regex;
use serde_json::Value;

use crate::exceptions::Files;
use crate::read::{split, Repo};
use crate::rules::{is_test, only_in_tests};

/// Names that are also ordinary words here: `an app`, `the registry`. They
/// count only as a whole quoted string or a whole part of a path: `"tv"`,
/// `/apps/`, `modules.tv`.
const ORDINARY: [&str; 11] = [
    "apps",
    "downloads",
    "garage",
    "intercept",
    "league",
    "logging",
    "matrix",
    "meeting",
    "monitoring",
    "registry",
    "tv",
];

/// Also a kind of model, in every list of models, so quoted it says nothing.
/// It counts only as part of a path to its folder.
const A_KIND_OF_MODEL: &str = "chat";

/// Where an app with a module.json is looked for, in the code alone. One that is
/// a folder of the contract is looked for in every file, its comments and the
/// documents too.
const READ: [&str; 7] = [
    "agent/",
    "ui/src/",
    "ui/public/",
    "controller-web/",
    "ios/",
    "website/src/",
    "nix/",
];

pub struct App {
    pub id: String,
    /// What others stand on. Measured like the rest, and marked.
    pub core: bool,
    /// `nix/modules/seerr/`, or `nix/modules/tv/sonarr/` in a group.
    pub dir: String,
    /// It has an app.json or a group.json.
    pub folder: bool,
    names: Names,
}

/// The folder under `root` that `file` says is an app or a group. One of a
/// group is a folder deeper, and `module.json` knows no groups.
pub(crate) fn folder_of<'a>(root: &str, file: &'a str) -> Option<&'a str> {
    let (dir, name) = file.strip_prefix(root)?.rsplit_once('/')?;
    let deep = match name {
        "app.json" => 1,
        "group.json" | "module.json" => 0,
        _ => return None,
    };
    (dir.matches('/').count() <= deep).then_some(dir)
}

/// Every app, from its folder.
pub fn apps(repo: &Repo) -> Vec<App> {
    let mut all = Vec::new();
    for file in &repo.files {
        let Some(dir) = folder_of("nix/modules/", file) else {
            continue;
        };
        let folder = !file.ends_with("/module.json");
        let module: Value = serde_json::from_str(&repo.text(file)).expect(file);
        all.push((format!("nix/modules/{dir}/"), folder, module));
    }
    let keys = |m: &Value, key: &str| -> Vec<String> {
        let keys = m[key].as_object().into_iter().flatten();
        keys.map(|(k, _)| k.clone()).collect()
    };
    let jobs = |m: &Value| [keys(m, "provides"), keys(m, "offers")].concat();
    let roles: BTreeSet<_> = all.iter().flat_map(|(_, _, m)| jobs(m)).collect();
    let app = |(dir, folder, m): &(String, bool, Value)| {
        let id = dir.trim_end_matches('/').rsplit('/').next().unwrap_or(dir);
        let mut names = keys(m, "runs");
        // A folder's part is a word inside it, and `<app>-<part>` outside.
        if *folder {
            for part in names.iter_mut().filter(|part| *part != id) {
                *part = format!("{id}-{part}");
            }
        }
        // The old words call two programs `Loki and Alloy`; a folder is one thing.
        let name = m["name"].as_str().unwrap_or_default();
        match folder {
            true => names.push(name.into()),
            false => names.extend(name.split(" and ").map(Into::into)),
        }
        names.retain(|n| !n.is_empty() && !roles.contains(n));
        names.push(id.into());
        App {
            id: id.into(),
            dir: dir.clone(),
            folder: *folder,
            core: matches!(m["kind"].as_str(), Some("infrastructure" | "core")),
            names: Names::new(&names),
        }
    };
    all.iter().map(app).collect()
}

impl App {
    /// Its folder, and in a group the group's own files: their lists may name an
    /// app that is not there.
    fn owns(&self, file: &str) -> bool {
        let up = self.dir.trim_end_matches('/').rsplit_once('/');
        let group = up.map(|(group, _)| group).filter(|g| *g != "nix/modules");
        let beside = file.rsplit_once('/').map(|(folder, _)| folder);
        file.starts_with(&self.dir) || (group.is_some() && beside == group)
    }
}

/// What finds an app's names.
struct Names {
    /// One of these is in every text, in small letters, that `text` is in.
    /// Asked first: it is quick, and most files name no app.
    hints: Vec<String>,
    text: Regex,
    path: Regex,
}

impl Names {
    fn new(names: &[String]) -> Self {
        // Two names can be one: `Seerr` and `seerr`.
        let words = |n: &String| {
            let words = n.to_lowercase();
            let words = words.split(|c: char| !c.is_alphanumeric());
            words.map(String::from).collect::<Vec<_>>()
        };
        let names: BTreeSet<_> = names.iter().map(words).collect();
        let (mut hints, mut text, mut path) = (Vec::new(), Vec::new(), Vec::new());
        for words in names {
            let name = words.join("[-_ ]?");
            if words == [A_KIND_OF_MODEL] {
                hints.push(name.clone());
                text.push(format!(r"\bmodules[./]{name}\b"));
                path.push(format!(r"(?:/modules/|/icon-){name}[/.]"));
                continue;
            }
            if ORDINARY.contains(&words.concat().as_str()) {
                hints.extend(["\"", "'", "`", "/", "."].map(|c| format!("{c}{name}")));
                text.push(format!(r#"["'`/](?i:{name})["'`/]|\bmodules\.{name}\b"#));
                path.push(format!(r"(?:/modules/|/icon-){name}[/.]"));
                continue;
            }
            hints.extend(words.iter().max_by_key(|w| w.len()).cloned());
            // Alone (`seerr`, `SEERR_URL`), or a word of a camelCase name
            // (`seerrUrl`, `readSeerr`).
            let title: String = words.iter().map(|w| capital(w)).collect();
            let camel = words[0].clone() + &title[words[0].len()..];
            let whole = format!(r"(?:\b|_)(?i:{name})(?:\b|_)");
            text.push(format!(r"{whole}|{title}(?:[A-Z_]|\b)|\b{camel}[A-Z]"));
            path.push(whole);
        }
        let regex = |all: Vec<String>| Regex::new(&all.join("|")).expect("a pattern of ours");
        Self {
            hints,
            text: regex(text),
            path: regex(path),
        }
    }
}

fn capital(word: &str) -> String {
    let mut all = word.chars();
    let first = all.next().into_iter().flat_map(char::to_uppercase);
    first.chain(all).collect()
}

/// A file whose words are ours to read.
fn read(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let folder = |f: &[&str]| file.split('/').any(|part| f.contains(&part));
    let recorded = [".json", ".html", ".txt", ".xml", ".tab"]
        .iter()
        .any(|end| name.ends_with(end))
        && folder(&["fixtures", "tests"]);
    !file.starts_with("agent/guards/")
        && !folder(&["generated", "autogenerated", "gen"])
        && !name.contains(".gen.")
        && ![".lock", "lock.json", "-lock.yaml"]
            .iter()
            .any(|end| name.ends_with(end))
        && !recorded
        && name != "cases.json"
        // Written by nix/tested/prove.sh, with the words of each app's maker.
        && file != "nix/tested/list.json"
}

/// The text without its comments, line for line.
fn said(file: &str, text: &str) -> String {
    let Some(split) = split(file, text) else {
        return text.to_string();
    };
    let pairs = text.chars().zip(split.comments.chars());
    pairs
        .map(|(c, comment)| if comment == ' ' || c == '\n' { c } else { ' ' })
        .collect()
}

/// `<app>: <file>` and how often the file names the app.
pub fn folders(repo: &Repo) -> Files {
    let apps = apps(repo);
    let files: Vec<_> = repo.files.iter().filter(|f| read(f)).collect();
    let part = files.len().div_ceil(8);
    std::thread::scope(|s| {
        let parts = files.chunks(part);
        let all: Vec<_> = parts
            .map(|files| s.spawn(|| named_in(repo, &apps, files)))
            .collect();
        let done = all.into_iter().flat_map(|t| t.join().expect("a part"));
        done.collect()
    })
}

fn named_in(repo: &Repo, apps: &[App], files: &[&String]) -> Files {
    let mut found = Files::new();
    for file in files {
        let all = repo.text(file);
        let code = said(file, &all);
        let old = READ.iter().any(|r| file.starts_with(r)) && !file.ends_with(".md");
        let small = all.to_lowercase();
        for app in apps {
            if app.owns(file) || !(app.folder || old) {
                continue;
            }
            let text = if app.folder { &all } else { &code };
            let App { id, names, .. } = app;
            let key = || format!("{id}: {file}");
            if names.path.is_match(file.as_str()) {
                found.entry(key()).or_default().add(0, "the file's name");
            }
            if !names.hints.iter().any(|h| small.contains(h.as_str())) {
                continue;
            }
            for m in names.text.find_iter(text) {
                let line = text[..m.start()].matches('\n').count();
                let what = text.lines().nth(line).unwrap_or("");
                let what: String = what.trim().chars().take(120).collect();
                found.entry(key()).or_default().add(line + 1, &what);
            }
        }
    }
    found
}

/// App, files outside, hits: the farthest first.
pub fn table(repo: &Repo, found: &Files) -> String {
    let tests = only_in_tests(repo);
    let of_tests = |file: &str| {
        is_test(file, &tests) || file.contains(".test.") || file.starts_with("nix/tests/")
    };
    let mut rows: BTreeMap<String, [u64; 3]> = BTreeMap::new();
    for app in apps(repo) {
        let name = if app.core { " (core)" } else { "" };
        let row = rows.entry(app.id.clone() + name).or_default();
        for (key, f) in found {
            let Some((id, file)) = key.split_once(": ") else {
                continue;
            };
            if id == app.id {
                row[0] += 1;
                row[1] += f.count;
                row[2] += if of_tests(file) { f.count } else { 0 };
            }
        }
    }
    let mut rows: Vec<_> = rows.into_iter().collect();
    rows.sort_by_key(|(_, [files, hits, _])| std::cmp::Reverse((*files, *hits)));
    let mut out = format!(
        "{:<28}{:>14}{:>7}{:>15}\n",
        "app", "files outside", "hits", "of them tests"
    );
    for (name, [files, hits, tests]) in rows {
        out += &format!("{name:<28}{files:>14}{hits:>7}{tests:>15}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(names: &[&str], text: &str) -> usize {
        let names: Vec<_> = names.iter().map(|n| n.to_string()).collect();
        let names = Names::new(&names);
        let found = names.text.find_iter(text).count();
        let small = text.to_lowercase();
        assert!(found == 0 || names.hints.iter().any(|h| small.contains(h.as_str())));
        found
    }

    #[test]
    fn a_name_is_found_however_code_writes_it() {
        let webui = ["open-webui", "Open WebUI"];
        for text in [
            "open-webui",
            "open_webui_url",
            "OPEN_WEBUI_URL",
            "Open WebUI",
            "openWebuiUrl",
            "readOpenWebui()",
        ] {
            assert_eq!(hits(&webui, text), 1, "{text}");
        }
        assert_eq!(hits(&["seerr"], "seerrs overseerr jellyseerr"), 0);
        assert_eq!(hits(&["n8n"], "n8n.io, an8n"), 1);
    }

    #[test]
    fn an_ordinary_word_counts_quoted_or_in_a_path() {
        assert_eq!(hits(&["tv"], "the tv, a tv_show, tvOS, \"tvos\""), 0);
        assert_eq!(hits(&["tv"], "\"tv\" /modules/tv/x modules.tv.enable"), 3);
        let chat = "\"mode\": \"chat\", modules.chat.enable, nix/modules/chat/app.json";
        assert_eq!(hits(&["chat"], chat), 2);
    }

    #[test]
    fn comments_and_recorded_answers_are_not_read() {
        let text = said("a.rs", "// seerr\nlet a = \"seerr\"; // seerr\n");
        assert_eq!(hits(&["seerr"], &text), 1);
        assert!(!read("agent/deploy/fixtures/apps.json"));
        assert!(!read("agent/Cargo.lock"));
        assert!(!read("nix/tested/list.json") && read("nix/tested/prove.sh"));
        assert!(read("nix/tests/parts.nix") && read("ui/public/icon-tv.svg"));
        assert!(read("agent/src/clock.rs"));
    }

    #[test]
    fn a_group_may_name_its_apps_and_they_not_each_other() {
        let app = App {
            id: "lamp".into(),
            core: false,
            dir: "nix/modules/desk/lamp/".into(),
            folder: true,
            names: Names::new(&["lamp".into()]),
        };
        assert!(app.owns("nix/modules/desk/lamp/app.json"));
        assert!(app.owns("nix/modules/desk/group.json"));
        assert!(!app.owns("nix/modules/desk/chair/app.json"));
        assert!(!app.owns("nix/modules/lamp.nix"));
    }
}
