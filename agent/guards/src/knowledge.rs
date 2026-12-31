//! What is known about an app stands once, in its folder, in the form of
//! `.claude/rules/knowledge.md`: the rules of that page that a program can
//! see. It reads a folder, so a home's own repository is held to the same
//! ones (src/bin/knowledge.rs). Whether a sentence is true, no program sees.

use std::collections::{BTreeMap, BTreeSet};

use regex_automata::meta::Regex;
use serde_json::Value;

use crate::exceptions::Files;
use crate::folders::folder_of;
use crate::read::{split, Repo};
use crate::temporary::temporary;

/// The repository that is read, and what it is read with.
pub struct Tree {
    pub repo: Repo,
    /// The engine, when `repo` is a home's: `<engine>/…` is there.
    pub engine: Option<Repo>,
    /// Folders of papers that say how things were on a day. Their links are
    /// followed; the files they name may be gone, and they may quote.
    pub papers: Vec<String>,
    /// `YYYY-MM-DD`: no wait began after it.
    pub today: String,
}

type Rule = fn(&Tree) -> Files;
/// Its name in the exceptions, what it does, and what to do about it.
pub const RULES: [(&str, Rule, &str); 8] = [
    (
        "knowledge_size",
        size,
        "A file that every session reads is short. Move what is about one app to its folder.",
    ),
    (
        "knowledge_form",
        form,
        "The AGENTS.md of a folder: a title, what it is, then only Traps, Decided, Hacks, \
         Waiting, in that order, none empty. A CLAUDE.md hides the AGENTS.md beside it.",
    ),
    (
        "knowledge_links",
        links,
        "A link, or a file named in backticks, leads nowhere.",
    ),
    (
        "knowledge_twice",
        twice,
        "The same sentence in two places. Keep it in the folder it is about.",
    ),
    (
        "knowledge_missing",
        missing,
        "An app's folder has something to say and no AGENTS.md.",
    ),
    (
        "knowledge_waiting",
        waiting,
        "A line under Waiting is: - <What we will do>. Waits for: <one of the five>. Since: \
         <YYYY-MM-DD>. (.claude/rules/knowledge.md, \"The folder file\")",
    ),
    (
        "knowledge_nobody",
        nobody,
        "Notes under custom/ about an app that is not there. Delete them with the app.",
    ),
    (
        "temporary",
        temporary,
        "temporary.json: [{ what, where, why, until }], and until is a day. What a comment calls \
         temporary has a row there. (.claude/rules/knowledge.md, \"What must go\")",
    ),
];

/// Folders under `custom/` that are about no app and hold only notes.
const AREAS: &[&str] = &[];
/// What stands in a folder's file, after what it is.
const HEADINGS: [&str; 4] = ["Traps", "Decided", "Hacks", "Waiting"];
/// Lines a header comment may have where no AGENTS.md is.
const HEADER: usize = 40;
/// Words of a sentence that is long enough to be the same one on purpose.
const WORDS: usize = 10;

pub(crate) fn regex(text: &str) -> Regex {
    Regex::new(text).expect("a pattern of ours")
}

fn is_agents(file: &str) -> bool {
    file == "AGENTS.md" || file.ends_with("/AGENTS.md")
}

fn markdown(repo: &Repo) -> impl Iterator<Item = &String> {
    repo.files.iter().filter(|f| f.ends_with(".md"))
}

/// The lines, with what is in a fenced block blank.
fn unfenced(text: &str) -> Vec<&str> {
    let mut fence = None;
    let blank = |line| {
        let mark = ["```", "~~~"]
            .into_iter()
            .find(|m| str::trim_start(line).starts_with(m));
        match (fence, mark) {
            (None, None) => return line,
            (None, some) => fence = some,
            (some, mark) if some == mark => fence = None,
            _ => {}
        }
        ""
    };
    text.lines().map(blank).collect()
}

/// Counted in what is begun of 100 lines and of 4 KB over, so that a file
/// that is too long cannot grow.
pub fn size(tree: &Tree) -> Files {
    let mut found = Files::new();
    for file in markdown(&tree.repo) {
        let (lines, kb) = if file == "AGENTS.md" {
            (200, 12)
        } else if is_agents(file) {
            (120, 8)
        } else if file.starts_with(".claude/rules/") {
            (250, 16)
        } else {
            continue;
        };
        let text = tree.repo.text(file);
        let (has, bytes) = (text.lines().count(), text.len());
        let over = has.saturating_sub(lines).div_ceil(100)
            + bytes.saturating_sub(kb * 1024).div_ceil(4096);
        if over > 0 {
            let one = found.entry(file.clone()).or_default();
            one.count = over as u64;
            one.lines.push(format!(
                "{has}: lines and {bytes} bytes; {lines} lines and {} bytes may be",
                kb * 1024
            ));
        }
    }
    found
}

pub fn form(tree: &Tree) -> Files {
    let mut found = Files::new();
    for file in &tree.repo.files {
        if file.rsplit('/').next() == Some("CLAUDE.md") {
            let one = found.entry(file.clone()).or_default();
            one.add(1, "call it AGENTS.md");
        }
        if !is_agents(file) || file == "AGENTS.md" {
            continue;
        }
        let text = tree.repo.text(file);
        let mut wrong = Vec::new();
        if !text.starts_with("# ") {
            wrong.push((1, "the first line is not a title".to_string()));
        }
        // Where the part began, its name, and whether it says anything.
        let mut part = (1, "the title", false);
        let mut next = 0;
        let lines = unfenced(&text);
        for (i, line) in lines.iter().enumerate().skip(1) {
            if !line.starts_with('#') {
                // A fence is blank here, and says something.
                part.2 |= !text.lines().nth(i).unwrap_or("").trim().is_empty();
                continue;
            }
            // A title can say it all.
            if !part.2 && next > 0 {
                wrong.push((part.0, format!("nothing under \"{}\"", part.1)));
            }
            let name = line.strip_prefix("## ").unwrap_or(line).trim();
            part = (i + 1, name, false);
            match HEADINGS.iter().position(|h| *h == name) {
                Some(at) if at >= next => next = at + 1,
                Some(_) => wrong.push((i + 1, format!("{line}: not in its place"))),
                None => wrong.push((i + 1, format!("{line}: not a heading of these files"))),
            }
        }
        if !part.2 {
            wrong.push((part.0, format!("nothing under \"{}\"", part.1)));
        }
        for (line, what) in wrong {
            found.entry(file.clone()).or_default().add(line, &what);
        }
    }
    found
}

pub(crate) fn there(repo: &Repo, path: &str) -> bool {
    let path = path.trim_end_matches('/');
    let folder = format!("{path}/");
    let mut from = repo.files.range(folder.clone()..);
    path.is_empty()
        || repo.files.contains(path)
        || from.next().is_some_and(|f| f.starts_with(&folder))
}

/// `link` as it is meant in `file`, from the root. None if it leaves it.
fn from_root(file: &str, link: &str) -> Option<String> {
    let mut path: Vec<_> = file.split('/').collect();
    path.pop();
    for part in link.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(path.pop()?),
            part => path.push(part),
        }
    }
    Some(path.join("/"))
}

pub fn links(tree: &Tree) -> Files {
    let link = regex(r"\]\(<?([^)#\s>]+)[^)]*\)");
    let code = regex(r"`([^`]+)`");
    let plain = regex(r"^[\w.@+/-]+$");
    let place = regex(r":[\d,:-]+$");
    let folders: BTreeSet<_> = (tree.repo.files.iter())
        .filter_map(|f| Some(f.split_once('/')?.0))
        .collect();
    let mut found = Files::new();
    let made = |path: &str| path.contains("/dist/") || path.contains(".gen.");
    for file in markdown(&tree.repo) {
        let paper = tree.papers.iter().any(|p| file.starts_with(p.as_str()));
        let text = tree.repo.text(file);
        for (i, line) in unfenced(&text).into_iter().enumerate() {
            let mut gone = Vec::new();
            // What is in backticks is no link, and stays as long as it was.
            let mut bare = line.to_string();
            for c in code.captures_iter(line) {
                let all = c.get_match().expect("it").range();
                bare.replace_range(all.clone(), &" ".repeat(all.len()));
                let name = &line[c.get_group(1).expect("a name").range()];
                let name = &name[..place.find(name).map_or(name.len(), |m| m.start())];
                let (repo, path) = match name.strip_prefix("<engine>/") {
                    Some(path) => (tree.engine.as_ref().unwrap_or(&tree.repo), path),
                    None => (&tree.repo, name),
                };
                let ours = path != name
                    || path
                        .split_once('/')
                        .is_some_and(|(first, _)| folders.contains(first));
                // Or beside this file. What a build makes is there after it.
                let near = || from_root(file, path).is_some_and(|p| there(&tree.repo, &p));
                let ours = ours && plain.is_match(path) && !made(path);
                if !paper && ours && !there(repo, path) && !near() {
                    gone.push(name.to_string());
                }
            }
            for c in link.captures_iter(&bare) {
                let to = &bare[c.get_group(1).expect("a link").range()];
                let away = to.contains("://") || to.starts_with("mailto:");
                if !away && !from_root(file, to).is_some_and(|p| there(&tree.repo, &p)) {
                    gone.push(to.to_string());
                }
            }
            for name in gone {
                found.entry(file.clone()).or_default().add(i + 1, &name);
            }
        }
    }
    found
}

/// Each long sentence of a text, in small letters and without its marks, and
/// the line it begins on. Headings, tables and fenced blocks have none.
fn sentences(text: &str) -> Vec<(usize, String)> {
    let item = regex(r"^\s*(?:[-*+]|\d+[.)])\s+");
    let mut out = Vec::new();
    let mut now: (usize, Vec<String>) = (0, Vec::new());
    let mut end = |now: &mut (usize, Vec<String>)| {
        if now.1.len() >= WORDS {
            out.push((now.0, now.1.join(" ")));
        }
        now.1.clear();
    };
    // The front matter is no sentence.
    let mut front = text.starts_with("---\n");
    for (i, line) in unfenced(text).into_iter().enumerate() {
        if front {
            front = i == 0 || line != "---";
            continue;
        }
        let start = item.find(line).map_or(0, |m| m.end());
        let line = line[start..].trim_start_matches(['>', ' ']);
        if start > 0 || line.is_empty() || line.starts_with(['#', '|']) {
            end(&mut now);
        }
        if line.starts_with(['#', '|']) {
            continue;
        }
        for word in line.split_whitespace() {
            let plain: String = (word.chars())
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect();
            if now.1.is_empty() {
                now.0 = i + 1;
            }
            if !plain.is_empty() {
                now.1.push(plain);
            }
            if word
                .trim_end_matches(['*', '_', '"', ')', '`'])
                .ends_with(['.', '!', '?', ':'])
            {
                end(&mut now);
            }
        }
    }
    end(&mut now);
    out
}

pub fn twice(tree: &Tree) -> Files {
    // Where each stands: whether that is the engine beside this, file, line.
    let mut all: BTreeMap<String, Vec<(bool, &String, usize)>> = BTreeMap::new();
    let engine = tree.engine.as_ref().map(|e| (true, e));
    for (beside, repo) in [(false, &tree.repo)].into_iter().chain(engine) {
        for file in markdown(repo) {
            let paper = tree.papers.iter().any(|p| file.starts_with(p.as_str()));
            // Every Apply writes a home's README of `site/` again, from the text
            // that made the example's.
            if !beside && (paper || file == "site/README.md") {
                continue;
            }
            for (line, said) in sentences(&repo.text(file)) {
                all.entry(said).or_default().push((beside, file, line));
            }
        }
    }
    let mut found = Files::new();
    for (said, places) in all.iter().filter(|(_, places)| places.len() > 1) {
        for here in places.iter().filter(|p| !p.0) {
            let others = places.iter().filter(|p| *p != here).map(|p| {
                let whose = if p.0 { "<engine>/" } else { "" };
                format!("{whose}{}:{}", p.1, p.2)
            });
            let others: Vec<_> = others.collect();
            let said: String = said.chars().take(80).collect();
            let what = format!("\"{said}…\" is also in {}", others.join(", "));
            found.entry(here.1.clone()).or_default().add(here.2, &what);
        }
    }
    found
}

/// The folders of `root`, one below it, that hold a file.
fn folders<'a>(repo: &'a Repo, root: &str) -> BTreeSet<&'a str> {
    let inside = |f: &'a String| Some(f.strip_prefix(root)?.split_once('/')?.0);
    repo.files.iter().filter_map(inside).collect()
}

/// The ids of every app of this repository and of the engine beside it.
fn ids(tree: &Tree) -> BTreeSet<&str> {
    let mut all = BTreeSet::new();
    for repo in [Some(&tree.repo), tree.engine.as_ref()]
        .into_iter()
        .flatten()
    {
        for root in ["nix/modules/", "nix/stacks/", "modules/"] {
            let dirs = repo.files.iter().filter_map(|f| folder_of(root, f));
            all.extend(dirs.map(|dir| dir.rsplit('/').next().unwrap_or(dir)));
        }
    }
    all
}

/// The GitHub accounts that are ours: an issue there is our own list.
fn accounts(tree: &Tree) -> Vec<String> {
    let mut all = Vec::new();
    for repo in [Some(&tree.repo), tree.engine.as_ref()]
        .into_iter()
        .flatten()
    {
        let read = |file| serde_json::from_str(&repo.text(file)).unwrap_or(Value::Null);
        let names: Value = read("agent/names/names.json");
        let site: Value = read("site/site.json");
        let repo = names["repo"].as_str().and_then(|r| r.split('/').next());
        all.extend(repo.map(str::to_lowercase));
        let trusted = site["github"]["trustedAccounts"].as_array();
        let trusted = trusted.into_iter().flatten().map(|a| &a["login"]);
        let more = trusted.chain([&site["github"]["app"]["owner"], &site["identity"]["owner"]]);
        all.extend(more.filter_map(|a| Some(a.as_str()?.to_lowercase())));
    }
    all
}

/// How many lines the comment has that a file opens with.
fn header(code: &str, comments: &str) -> usize {
    let pairs = code.lines().zip(comments.lines());
    pairs
        .take_while(|(code, comment)| code.trim().is_empty() && !comment.trim().is_empty())
        .count()
}

/// One for each folder, whatever number of signs it has.
pub fn missing(tree: &Tree) -> Files {
    let sign = regex(r"\b(?:HACK|TODO)\b|(?i:\bwork-?arounds?\b)");
    let issue = regex(r"github\.com/([\w.-]+)/[\w.-]+/(?:issues|pull)/\d+");
    let (ids, ours) = (ids(tree), accounts(tree));
    let mut found = Files::new();
    for root in ["nix/modules/", "modules/", "custom/"] {
        for id in folders(&tree.repo, root) {
            let folder = format!("{root}{id}/");
            if !ids.contains(id) || tree.repo.files.contains(&format!("{folder}AGENTS.md")) {
                continue;
            }
            let mut signs = Vec::new();
            for file in tree.repo.files.iter().filter(|f| f.starts_with(&folder)) {
                let text = tree.repo.text(file);
                let Some(split) = split(file, &text) else {
                    continue;
                };
                let name = &file[folder.len()..];
                let long = header(&split.code, &split.comments);
                if long > HEADER {
                    signs.push(format!("a header of {long} lines in {name}"));
                }
                for (i, line) in split.comments.lines().enumerate() {
                    let theirs = issue.captures_iter(line).any(|c| {
                        let owner = &line[c.get_group(1).expect("an owner").range()];
                        !ours.contains(&owner.to_lowercase())
                    });
                    let at = i + 1;
                    if let Some(m) = sign.find(line) {
                        signs.push(format!("\"{}\" in {name}:{at}", &line[m.range()]));
                    } else if theirs {
                        signs.push(format!("somebody else's issue in {name}:{at}"));
                    }
                }
            }
            if !signs.is_empty() {
                let one = found
                    .entry(folder.trim_end_matches('/').into())
                    .or_default();
                one.count = 1;
                one.lines = signs.into_iter().map(|s| format!(" {s}")).collect();
            }
        }
    }
    found
}

/// A day that exists, `YYYY-MM-DD`.
pub(crate) fn is_day(text: &str) -> bool {
    let mut parts = text.split('-').map(|p| (p.len(), p.parse::<u32>().ok()));
    let (Some((4, Some(year))), Some((2, Some(month))), Some((2, Some(day))), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    (1..=days).contains(&day)
}

/// Every wait in the form: its file, its line, and what it waits for.
pub(crate) fn waits(tree: &Tree) -> Vec<(String, usize, String)> {
    let item = regex(r"^- \S.*\. Waits for: (.+)\. Since: \S+\.$");
    let mut all = Vec::new();
    for file in tree.repo.files.iter().filter(|f| is_agents(f)) {
        let text = tree.repo.text(file);
        let mut inside = false;
        for (i, line) in unfenced(&text).into_iter().enumerate() {
            if line.starts_with('#') {
                inside = line.trim_end() == "## Waiting";
            } else if let Some(c) = item.captures_iter(line).next().filter(|_| inside) {
                let on = &line[c.get_group(1).expect("a part").range()];
                all.push((file.clone(), i + 1, on.to_string()));
            }
        }
    }
    all
}

pub fn waiting(tree: &Tree) -> Files {
    let item = regex(r"^- \S.*\. Waits for: (.+)\. Since: (\S+)\.$");
    let on = regex(concat!(
        r"^(?:https://github\.com/[\w.-]+/[\w.-]+/",
        r"(?:issues/\d+|pull/\d+(?: in a release)?|releases from v\d+(?:\.\d+)*)",
        r"|the operator)$"
    ));
    let mut found = Files::new();
    for file in tree.repo.files.iter().filter(|f| is_agents(f)) {
        let text = tree.repo.text(file);
        let mut inside = false;
        // Whether a line stands above, for the detail to belong to.
        let mut above = false;
        for (i, line) in unfenced(&text).into_iter().enumerate() {
            if line.starts_with('#') {
                (inside, above) = (line.trim_end() == "## Waiting", false);
                continue;
            }
            if !inside || line.trim().is_empty() || (above && line.starts_with("  ")) {
                continue;
            }
            above = true;
            let mut parts = item.captures_iter(line);
            let wrong = match parts.next() {
                None => Some("not in the form"),
                Some(c) => {
                    let part = |n| &line[c.get_group(n).expect("a part").range()];
                    let (wait, since) = (part(1), part(2));
                    if !on.is_match(wait) && !is_day(wait) {
                        Some("waits for none of the five")
                    } else if !is_day(since) {
                        Some("since a day that does not exist")
                    } else if since > tree.today.as_str() {
                        Some("since a day that has not come")
                    } else {
                        None
                    }
                }
            };
            if let Some(wrong) = wrong {
                let one = found.entry(file.clone()).or_default();
                one.add(i + 1, &format!("{wrong}: {line}"));
            }
        }
    }
    found
}

/// A folder under `custom/` that is only notes is about an app that is there.
pub fn nobody(tree: &Tree) -> Files {
    let ids = ids(tree);
    let mut found = Files::new();
    for id in folders(&tree.repo, "custom/") {
        let folder = format!("custom/{id}/");
        let mut inside = tree.repo.files.iter().filter(|f| f.starts_with(&folder));
        let only = inside.all(|f| f[folder.len()..] == *"AGENTS.md");
        if only && !ids.contains(id) && !AREAS.contains(&id) {
            let one = found.entry(format!("{folder}AGENTS.md")).or_default();
            one.add(1, &format!("no app has the id {id}"));
        }
    }
    found
}
