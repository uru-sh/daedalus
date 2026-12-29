//! The rules. Each reads the whole repository and answers what it found, by
//! file; tests/guards.rs compares that with the list.

use serde_json::Value;
use std::collections::BTreeSet;

use regex_automata::meta::Regex;

use crate::exceptions::Files;
use crate::read::{shipped, split, Repo};

fn regex(text: &str) -> Regex {
    Regex::new(text).expect("a pattern of ours")
}

/// Whether a Rust file is there for the tests alone.
pub(crate) fn is_test(file: &str, only: &BTreeSet<String>) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let folder = |f: &str| file.split('/').any(|part| part == f);
    name == "tests.rs"
        || name.ends_with("_tests.rs")
        || folder("tests")
        || folder("examples")
        || folder("interop")
        || file.starts_with("agent/lab/")
        || only
            .iter()
            .any(|m| file == format!("{m}.rs") || file.starts_with(&format!("{m}/")))
}

/// Modules that a `#[cfg(test)] mod x;` brings in, as `folder/x`.
pub(crate) fn only_in_tests(repo: &Repo) -> BTreeSet<String> {
    let named =
        regex(r"#\[cfg\([^\]]*\btest\b[^\]]*\)\]\s*(?:pub(?:\([a-z]+\))? )?mod ([a-z0-9_]+);");
    let mut out = BTreeSet::new();
    for file in repo.rust() {
        let text = repo.text(file);
        let folder = match file.rsplit_once('/') {
            Some((folder, "mod.rs" | "lib.rs" | "main.rs")) => folder.to_string(),
            _ => file.trim_end_matches(".rs").to_string(),
        };
        for c in named.captures_iter(&text) {
            let name = &text[c.get_group(1).expect("a name").range()];
            out.insert(format!("{folder}/{name}"));
        }
    }
    out
}

/// Every line of code that `pattern` is in, in the Rust that ships. A file in
/// `home` is where it belongs.
fn code(repo: &Repo, pattern: &str, home: &dyn Fn(&str) -> bool) -> Files {
    let pattern = regex(pattern);
    let tests = only_in_tests(repo);
    let mut found = Files::new();
    for file in repo.rust() {
        if home(file) || is_test(file, &tests) {
            continue;
        }
        let text = repo.text(file);
        let code = split(file, &text).expect("Rust").code;
        for (i, line) in shipped(&code).lines().enumerate() {
            for _ in pattern.find_iter(line) {
                let said = text.lines().nth(i).unwrap_or(line);
                found.entry(file.clone()).or_default().add(i + 1, said);
            }
        }
    }
    found
}

/// Cause 5: waiting, and running a program, have one place each.
pub fn sleeps(repo: &Repo) -> Files {
    code(repo, r"\bthread::sleep\(", &|f| f == "agent/src/util.rs")
}
pub fn programs(repo: &Repo) -> Files {
    code(repo, r"\bCommand::new\(", &|f| f == "agent/src/exec.rs")
}
pub fn waits(repo: &Repo) -> Files {
    code(repo, r"\.try_wait\(", &|f| f == "agent/src/exec.rs")
}
pub fn clocks(repo: &Repo) -> Files {
    code(repo, r"\bSystemTime::now\(", &|f| {
        matches!(f, "agent/src/time.rs" | "agent/core/src/time.rs")
    })
}

/// Cause 7: which system this is, is asked in `os/`.
pub fn systems(repo: &Repo) -> Files {
    code(repo, r"\btarget_os\b", &|f| f.split('/').any(|p| p == "os"))
}

/// Cause 6. From the bottom: what everything is built on, the system, the
/// computer, the home, its pages. A file names only what is below it.
const AREAS: [(&str, &str); 4] = [
    ("os", r"\bcrate::(?:os)\b"),
    ("node", r"\bcrate::(?:node)\b"),
    ("controller", r"\bcrate::(?:controller)\b"),
    ("service/web", r"\bcrate::service::web\b"),
];

fn area(file: &str) -> Option<usize> {
    let inside = file.strip_prefix("agent/src/")?;
    let at = |(i, (folder, _)): (usize, &(&str, &str))| {
        let rest = inside.strip_prefix(folder)?;
        rest.starts_with(['/', '.']).then_some(i + 1)
    };
    let known = AREAS.iter().enumerate().find_map(at);
    // `core/` is the floor. What is beside the areas may start all of them.
    known.or_else(|| inside.starts_with("core/").then_some(0))
}

pub fn arrows(repo: &Repo) -> Files {
    let mut found = Files::new();
    for (i, (_, named)) in AREAS.iter().enumerate() {
        let up = code(repo, named, &|f| area(f).is_none_or(|a| a > i));
        for (file, more) in up {
            let all = found.entry(file).or_default();
            all.count += more.count;
            all.lines.extend(more.lines);
        }
    }
    found
}

/// The apps that bring code, one for each folder: under `code/`, or anywhere in
/// one that is not a folder with an app.json yet. Everything else says all of it
/// in data.
pub fn code_folders(repo: &Repo) -> Files {
    let below = |f: &String| Some(f.strip_prefix("nix/modules/")?.to_string());
    let folder = |f: String| Some(f.strip_suffix("/app.json")?.to_string());
    let apps: BTreeSet<_> = repo
        .files
        .iter()
        .filter_map(below)
        .filter_map(folder)
        .collect();
    let mut found = Files::new();
    for file in repo.files.iter().filter_map(below) {
        let code = [
            ".rs", ".nix", ".ts", ".tsx", ".js", ".mjs", ".sh", ".py", ".go",
        ];
        if !code.iter().any(|end| file.ends_with(end)) {
            continue;
        }
        // One of a group is a folder deeper.
        let ends = file.match_indices('/').map(|(at, _)| &file[..at]);
        let first = ends.clone().next();
        let Some(app) = ends.into_iter().find(|f| apps.contains(*f)).or(first) else {
            continue;
        };
        let one = found.entry(format!("nix/modules/{app}")).or_default();
        if one.count == 0 {
            one.add(0, &file);
        }
    }
    found
}

/// Cause 6: how long a file may be. What is over is counted in hundreds of
/// lines, begun ones too, so that a long file cannot grow.
fn long(repo: &Repo, most: usize, of: &dyn Fn(&str) -> bool) -> Files {
    let mut found = Files::new();
    for file in repo.files.iter().filter(|f| of(f)) {
        let lines = repo.text(file).lines().count();
        if lines > most {
            let one = found.entry(file.clone()).or_default();
            one.count = lines.div_ceil(100) as u64;
            one.lines.push(format!(
                "{lines}: lines, counted in hundreds; {most} may be"
            ));
        }
    }
    found
}
pub fn long_rust(repo: &Repo) -> Files {
    long(repo, 800, &|f| f.ends_with(".rs"))
}
/// A page's file past this is several components in a coat. What is generated
/// or the kit's own is as long as it is.
pub fn long_screens(repo: &Repo) -> Files {
    long(repo, 400, &|f| {
        f.starts_with("ui/src/")
            && f.ends_with(".tsx")
            && !f.ends_with(".gen.tsx")
            && !f.starts_with("ui/src/components/ui/")
    })
}

/// Cause 8: a test that does not run by itself is run by a script it names,
/// which a workflow runs, or by another test of its file.
pub fn unrun(repo: &Repo) -> Files {
    let ignored = regex(r#"#\[ignore(?:\s*=\s*"([^"]*)")?\]"#);
    let script = regex(r"[\w./-]+\.sh");
    // In a command, not in a list of what is linted.
    let run = regex(r"(?m)(?:^|[\s;&|])(?:(?:bash|sh)|run:) ([\w./-]+\.sh)\b");
    let by = regex(r"^run by (\w+)$");
    // What the workflows say themselves, and the steps they run with ./dev.
    let steps: Value = serde_json::from_str(&repo.text("dev.d/steps.json")).expect("the steps");
    let steps = steps.as_array().into_iter().flatten();
    let mut commands: Vec<_> = steps
        .filter_map(|s| s["run"].as_str().map(String::from))
        .collect();
    for file in repo.files.iter().filter(|f| f.starts_with(".github/")) {
        commands.extend(split(file, &repo.text(file)).map(|s| s.code));
    }
    // A proof is run by name, `./dev prove`.
    let proofs: Value =
        serde_json::from_str(&repo.text("nix/tests/proofs.json")).expect("the proofs");
    let proofs = proofs.as_array().into_iter().flatten();
    commands.extend(proofs.filter_map(|p| Some(format!("bash {}", p["run"].as_str()?))));
    let mut started = BTreeSet::new();
    for text in &commands {
        for c in run.captures_iter(text) {
            started.insert(text[c.get_group(1).expect("a script").range()].to_string());
        }
    }
    let mut found = Files::new();
    for file in repo.rust() {
        let text = repo.text(file);
        for c in ignored.captures_iter(&text) {
            let why = c.get_group(1).map_or("", |s| &text[s.range()]);
            let by_script = script.find(why).is_some_and(|m| {
                let named = &why[m.range()];
                let inside = named.strip_prefix("agent/").unwrap_or(named);
                repo.files.contains(named) && (started.contains(named) || started.contains(inside))
            });
            let by_test = by.captures_iter(why).next().is_some_and(|c| {
                let test = &why[c.get_group(1).expect("a test").range()];
                regex(&format!(r"#\[test\]\s*fn {test}\(")).is_match(&text)
            });
            if !by_script && !by_test {
                let at = text[..c.get_match().expect("it").start()].lines().count();
                found.entry(file.clone()).or_default().add(at + 1, why);
            }
        }
    }
    found
}

/// Cause 2: a comment that names a file names one that is there. A path is
/// told by its end, as people write it: `node/orders.rs`. `<id>` and `*` stand
/// for any, and of `{a,b}` each is there. Another program's file, or one of
/// an older commit, says whose it is: `railpack:core/mise/install.go`.
pub fn gone(repo: &Repo) -> Files {
    let named = regex(concat!(
        r"[\w.@$<>*{},~+\[\]:/-]*[\w>*}\]]",
        r"\.(?:rs|tsx?|mjs|cjs|nix|sh|swift|py|ps1|go|css|sql)\b"
    ));
    let mut found = Files::new();
    for file in &repo.files {
        let text = repo.text(file);
        let Some(split) = split(file, &text) else {
            continue;
        };
        for (i, line) in split.comments.lines().enumerate() {
            for m in named.find_iter(line) {
                let name = &line[m.range()];
                // A call or a longer name is not a file.
                let after = line[m.end()..].chars().next().unwrap_or(' ');
                if matches!(after, '(' | '/' | '-') || is_there(repo, name) {
                    continue;
                }
                found.entry(file.clone()).or_default().add(i + 1, name);
            }
        }
    }
    found
}

fn is_there(repo: &Repo, name: &str) -> bool {
    // An address, or a place on a computer.
    if name.contains("://") || name.starts_with(['/', '~', '$']) {
        return true;
    }
    if name
        .split_once(':')
        .is_some_and(|(whose, _)| !whose.is_empty())
    {
        return true;
    }
    if let Some((before, (some, after))) =
        (name.split_once('{')).and_then(|(before, rest)| Some((before, rest.split_once('}')?)))
    {
        let one = |one: &str| is_there(repo, &format!("{before}{one}{after}"));
        return some.split(',').all(one);
    }
    // The last of two joined by a comma.
    let mut name = name.rsplit([':', ',']).next().unwrap_or(name);
    while let Some(rest) = name.strip_prefix("../").or_else(|| name.strip_prefix("./")) {
        name = rest;
    }
    // Written by a build, and not kept.
    if name.is_empty() || name.starts_with(['.', '*']) || name.ends_with(".gen.ts") {
        return true;
    }
    let ends = |file: &String| {
        file.strip_suffix(name)
            .is_some_and(|before| before.is_empty() || before.ends_with('/'))
    };
    if repo.files.iter().any(ends) {
        return true;
    }
    if !name.contains(['<', '*', '$', '[']) {
        return false;
    }
    let mut any = String::from("(?:^|/)");
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '<' | '[' => {
                depth += 1;
                any.push_str("[^/]*");
            }
            '>' | ']' => depth -= 1,
            _ if depth > 0 => {}
            '*' | '$' => any.push_str("[^/]*"),
            '.' | '+' => any.extend(['\\', c]),
            c => any.push(c),
        }
    }
    let any = regex(&(any + "$"));
    repo.files.iter().any(|f| any.is_match(f.as_str()))
}
