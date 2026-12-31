//! Each rule of src/knowledge.rs on a small made-up folder: it says nothing of
//! what is right, and finds what is wrong.

use std::path::PathBuf;

use daedalus_guards::exceptions::Files;
use daedalus_guards::knowledge::{self, Tree};
use daedalus_guards::read::Repo;
use daedalus_guards::temporary;

/// A folder that goes with the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let name = format!("daedalus-knowledge-{}-{name}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        for (file, text) in files {
            let file = root.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        Self(root)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tree(home: &Folder, engine: Option<&Folder>) -> Tree {
    Tree {
        repo: Repo::at(&home.0),
        engine: engine.map(|e| Repo::at(&e.0)),
        papers: vec!["docs/plan/".into()],
        today: "2026-06-15".into(),
    }
}

/// `file: count` of what a rule finds in these files.
fn found(name: &str, rule: fn(&Tree) -> Files, files: &[(&str, &str)]) -> Vec<String> {
    said(&rule(&tree(&Folder::new(name, files), None)))
}

fn said(found: &Files) -> Vec<String> {
    let one = |(file, f): (&String, &daedalus_guards::exceptions::Found)| {
        assert!(!f.lines.is_empty(), "{file} says nothing");
        format!("{file}: {}", f.count)
    };
    found.iter().map(one).collect()
}

const NONE: [&str; 0] = [];

#[test]
fn a_file_that_every_session_reads_is_short() {
    let (at, over) = ("a\n".repeat(200), "a\n".repeat(201));
    let (folder, rule) = ("a\n".repeat(121), "a\n".repeat(251));
    let wide = "a".repeat(8 * 1024 + 1);
    assert_eq!(
        found("size-0", knowledge::size, &[("AGENTS.md", &at)]),
        NONE
    );
    let files = [
        ("AGENTS.md", &*over),
        ("custom/tv/AGENTS.md", &folder),
        ("custom/wide/AGENTS.md", &wide),
        (".claude/rules/a.md", &rule),
        ("docs/long.md", &rule),
    ];
    assert_eq!(
        found("size-1", knowledge::size, &files),
        [
            ".claude/rules/a.md: 1",
            "AGENTS.md: 1",
            "custom/tv/AGENTS.md: 1",
            "custom/wide/AGENTS.md: 1"
        ]
    );
}

#[test]
fn a_folders_file_has_its_parts_in_their_order() {
    let good = "# TV\n\nFilms.\n\n## Traps\n\n- One.\n\n## Waiting\n\n```\n## no heading\n```\n";
    let files = [
        // The root's has headings of its own.
        ("AGENTS.md", "# All\n\n## Anything\n"),
        ("a/AGENTS.md", good),
        (
            "b/AGENTS.md",
            "# B\n\nB.\n\n## Waiting\n\n- x\n\n## Traps\n\n- y\n",
        ),
        ("c/AGENTS.md", "# C\n\nC.\n\n## Notes\n\n- x\n"),
        ("d/AGENTS.md", "# D\n\n## Traps\n\n## Hacks\n\n- x\n"),
        ("e/AGENTS.md", "E.\n"),
        ("f/CLAUDE.md", "# F\n"),
        (
            "g/AGENTS.md",
            "# G\n\nG.\n\n## Traps\n\n- x\n\n### More\n\n- y\n",
        ),
    ];
    assert_eq!(
        found("form", knowledge::form, &files),
        [
            "b/AGENTS.md: 1",
            "c/AGENTS.md: 1",
            "d/AGENTS.md: 1",
            "e/AGENTS.md: 2",
            "f/CLAUDE.md: 1",
            "g/AGENTS.md: 1"
        ]
    );
}

#[test]
fn a_link_and_a_named_file_lead_somewhere() {
    let engine = Folder::new("links-engine", &[("nix/modules/tv/tv.nix", "")]);
    let good = "[a](docs/b.md#part) [c](https://x.org/y) [d](#here) [e](docs)\n\
                `custom/tv.nix:12` `custom/` `<engine>/nix/modules/tv/` `custom/<id>/x.nix`\n\
                `custom/*.nix` `docs/near.md` `docs/dist/a.js` `src/lib/of-an-app.ts` `[no](link.md)`\n\
                ```\n[no](link.md) `custom/no.nix`\n```\n";
    let bad = "`custom/gone.nix` [a](gone.md) [out](../../x.md)\n`<engine>/nix/gone.nix`\n";
    let home = Folder::new(
        "links",
        &[
            ("README.md", good),
            ("docs/b.md", bad),
            ("docs/near.md", "`docs/b.md`, or beside: `docs/deep.md`\n"),
            ("docs/docs/deep.md", ""),
            // What was there on its day; a link still leads somewhere.
            ("docs/plan/log.md", "`custom/gone.nix` [a](gone.md)\n"),
            ("custom/tv.nix", ""),
        ],
    );
    let found = knowledge::links(&tree(&home, Some(&engine)));
    assert_eq!(said(&found), ["docs/b.md: 4", "docs/plan/log.md: 1"]);
    assert_eq!(found["docs/b.md"].lines[3], "2: <engine>/nix/gone.nix");
}

#[test]
fn a_sentence_stands_once() {
    let long = "The tunnel looks healthy while it restarts in a loop inside";
    // Other marks, other letters, over two lines, in a list.
    let again = format!("Short one here. {}.\n", long.to_uppercase());
    let broken = format!("- **{}**.\n", long.replace("while it", "while\n  it"));
    let own = format!("| {long} |\n\n## {long}\n\n```\n{long}.\n```\n\nShort one here.\n");
    let engine = Folder::new(
        "twice-engine",
        &[("nix/a.md", &broken), ("nix/b.md", &broken)],
    );
    let home = Folder::new(
        "twice",
        &[
            ("a.md", &again),
            ("b.md", &own),
            ("site/README.md", &again),
            ("docs/plan/log.md", &broken),
        ],
    );
    assert_eq!(said(&knowledge::twice(&tree(&home, None))), NONE);
    let found = knowledge::twice(&tree(&home, Some(&engine)));
    // What the engine says twice is the engine's to see.
    assert_eq!(said(&found), ["a.md: 1"]);
    assert!(found["a.md"].lines[0].ends_with("<engine>/nix/a.md:1, <engine>/nix/b.md:1"));
    assert_eq!(
        said(&knowledge::twice(&tree(&engine, None))),
        ["nix/a.md: 1", "nix/b.md: 1"]
    );
}

#[test]
fn an_app_with_something_to_say_has_its_file() {
    let (short, long) = ("# a\n".repeat(40), "# a\n".repeat(41));
    let nix = |text: &str| format!("{text}{{ }}\n");
    let files = [
        (
            "agent/names/names.json",
            r#"{"repo": "ours/engine"}"#.into(),
        ),
        ("nix/modules/quiet/module.json", "{}".into()),
        ("nix/modules/quiet/quiet.nix", nix(&short)),
        (
            "nix/modules/quiet/ours.sh",
            "# github.com/ours/a/issues/1\necho TODO\n".into(),
        ),
        ("nix/modules/long/module.json", "{}".into()),
        ("nix/modules/long/long.nix", nix(&long)),
        ("nix/modules/hack/module.json", "{}".into()),
        ("nix/modules/hack/hack.nix", nix("# A workaround.\n")),
        ("nix/modules/hack/two.nix", nix("# TODO\n")),
        ("nix/modules/issue/module.json", "{}".into()),
        (
            "nix/modules/issue/a.nix",
            nix("# https://github.com/them/b/pull/2\n"),
        ),
        ("nix/modules/told/module.json", "{}".into()),
        ("nix/modules/told/told.nix", nix(&long)),
        ("nix/modules/told/AGENTS.md", "# Told\n".into()),
    ];
    let files: Vec<_> = files.iter().map(|(f, t)| (*f, t.as_str())).collect();
    assert_eq!(
        found("missing", knowledge::missing, &files),
        [
            "nix/modules/hack: 1",
            "nix/modules/issue: 1",
            "nix/modules/long: 1"
        ]
    );
}

#[test]
fn a_wait_is_one_line_in_the_form() {
    let good = "# A\n\nA.\n\n## Waiting\n\n\
        - Do a. Waits for: https://github.com/a/b/pull/1. Since: 2026-06-15.\n  More of it.\n\
        - Do b. Waits for: https://github.com/a/b.c/issues/2. Since: 2026-01-01.\n\
        - Do c. Waits for: https://github.com/a/b/pull/1 in a release. Since: 2026-01-01.\n\
        - Do d. Waits for: https://github.com/a/b/releases from v3.42.0. Since: 2026-01-01.\n\
        - Do e. Waits for: 2028-02-29. Since: 2026-01-01.\n\n  Look at x.\n\
        - Do f. Waits for: the operator. Since: 2026-01-01.\n";
    let one = |wait: &str, since: &str| {
        format!("# A\n\nA.\n\n## Waiting\n\n- Do it. Waits for: {wait}. Since: {since}.\n")
    };
    let bad = [
        one("https://gitlab.com/a/b/issues/2", "2026-01-01"),
        one("https://github.com/a/b/issues/2 in a release", "2026-01-01"),
        one("https://github.com/a/b/releases from 3.42", "2026-01-01"),
        one("the next version", "2026-01-01"),
        one("2027-02-29", "2026-01-01"),
        one("the operator", "2026-06-16"),
        one("the operator", "2026-13-01"),
        one("the operator", "yesterday"),
        "# A\n\n## Waiting\n\n- Do it when it is out.\n".into(),
        "# A\n\n## Waiting\n\nNothing now.\n".into(),
    ];
    let names: Vec<_> = (0..bad.len()).map(|i| format!("{i}/AGENTS.md")).collect();
    let mut files = vec![("good/AGENTS.md", good)];
    files.extend(
        names
            .iter()
            .zip(&bad)
            .map(|(n, t)| (n.as_str(), t.as_str())),
    );
    let all: Vec<_> = names.iter().map(|n| format!("{n}: 1")).collect();
    assert_eq!(found("waiting", knowledge::waiting, &files), all);
}

#[test]
fn notes_go_with_their_app() {
    let engine = Folder::new(
        "nobody-engine",
        &[
            ("nix/modules/tv/module.json", "{}"),
            ("nix/modules/desk/group.json", "{}"),
            ("nix/modules/desk/lamp/app.json", "{}"),
        ],
    );
    let home = Folder::new(
        "nobody",
        &[
            ("modules/own/module.json", "{}"),
            ("custom/own/AGENTS.md", ""),
            ("custom/tv/AGENTS.md", ""),
            ("custom/desk/AGENTS.md", ""),
            ("custom/lamp/AGENTS.md", ""),
            ("custom/gone/AGENTS.md", ""),
            ("custom/more/AGENTS.md", ""),
            ("custom/more/default.nix", ""),
        ],
    );
    let found = knowledge::nobody(&tree(&home, Some(&engine)));
    assert_eq!(said(&found), ["custom/gone/AGENTS.md: 1"]);
}

fn row(what: &str, place: &str, until: &str) -> String {
    format!(r#"{{"what":"{what}","where":"{place}","why":"Because.","until":"{until}"}}"#)
}

#[test]
fn what_is_temporary_has_a_row_with_a_day() {
    let notes = "# Temporary: until the new one is there.\n{ }\n";
    let files = |list: &str| {
        said(&temporary::temporary(&tree(
            &Folder::new(
                "temporary",
                &[
                    ("temporary.json", list),
                    ("custom/a.nix", notes),
                    ("custom/b/b.sh", "# It stays. TEMPORARY, for the trial.\n"),
                    ("custom/c.nix", "# Writes a temporary file, for now.\n{ }\n"),
                    ("custom/d.nix", "\"Temporary: a word of the program\"\n"),
                ],
            ),
            None,
        )))
    };
    let (a, b) = (
        row("a", "custom/a.nix", "2027-01-01"),
        row("b", "custom/b/", "2027-01-01"),
    );
    // A day that has come is not this rule's: it stops no landing.
    let past = row("b", "custom/b", "2020-01-01");
    assert_eq!(files(&format!("[{a},{b}]")), NONE);
    assert_eq!(files(&format!("[{a},{past}]")), NONE);
    assert_eq!(files("[]"), ["custom/a.nix: 1", "custom/b/b.sh: 1"]);
    for wrong in [
        row("c", "custom/gone.nix", "2027-01-01"),
        row("c", "", "2027-01-01"),
        row("c", "custom/a.nix", "2027-02-30"),
        row("c", "custom/a.nix", "soon"),
        row(" ", "custom/a.nix", "2027-01-01"),
        b.clone(),
        a.replace("Because.", ""),
    ] {
        let got = files(&format!("[{a},{b},{wrong}]"));
        assert_eq!(got, ["temporary.json: 1"], "{wrong}");
    }
    for wrong in ["{", "{}", r#"[{"what":"a"}]"#] {
        assert_eq!(files(wrong).last().unwrap(), "temporary.json: 1", "{wrong}");
    }
    let more = a.replace("{", r#"{"until when":"later","#);
    assert_eq!(
        files(&format!("[{more}]")).last().unwrap(),
        "temporary.json: 1"
    );
}

#[cfg(unix)]
#[test]
fn a_link_to_a_folder_is_a_place() {
    let list = format!("[{}]", row("a", "old", "2027-01-01"));
    let home = Folder::new("link", &[("temporary.json", &*list), ("new/a.nix", "")]);
    assert_eq!(
        said(&temporary::temporary(&tree(&home, None))),
        ["temporary.json: 1"]
    );
    std::os::unix::fs::symlink("new", home.0.join("old")).unwrap();
    let found = temporary::temporary(&tree(&home, None));
    assert!(found.is_empty());
}

#[test]
fn a_day_that_came_is_said() {
    let list = format!(
        "[{},{},{}]",
        row("yesterday", "a.nix", "2026-06-14"),
        row("today", "a.nix", "2026-06-15"),
        row("tomorrow", "a.nix", "2026-06-16")
    );
    let waits = "# A\n\nA.\n\n## Waiting\n\n\
        - Do a. Waits for: 2026-06-15. Since: 2026-01-01.\n\
        - Do b. Waits for: 2026-06-16. Since: 2026-01-01.\n\
        - Do c. Waits for: the operator. Since: 2026-01-01.\n";
    let home = Folder::new(
        "ended",
        &[
            ("temporary.json", &*list),
            ("a.nix", ""),
            ("a/AGENTS.md", waits),
        ],
    );
    assert_eq!(
        temporary::ended(&tree(&home, None)),
        [
            "temporary.json since 2026-06-14: yesterday (a.nix)",
            "temporary.json since 2026-06-15: today (a.nix)",
            "a/AGENTS.md:7 since 2026-06-15"
        ]
    );
    let none = Folder::new("ended-none", &[("a.nix", "")]);
    assert_eq!(temporary::ended(&tree(&none, None)), NONE);
}
