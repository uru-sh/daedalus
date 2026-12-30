//! daedalus-folders: everything Daedalus knows about an app is in one folder,
//! and this is the only thing that reads one (docs: the contract). `walk` gives
//! every folder whole, or the sentences that say why not: a wrong one never
//! stops another.
//!
//! What a folder may hold is `KINDS`: the names, and one handler for each.
//! NixOS reads the answer through `daedalus-plan index`, while it evaluates; a
//! home without NixOS calls `walk` when it starts.

pub mod app;
pub mod chars;
pub mod code;
mod drawn;
pub mod group;
pub mod home;
pub mod json;
pub mod names;
pub mod offers;
pub mod page;
mod root;
pub mod says;
pub mod take;
pub mod versions;

pub use root::Root;

use json::At;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The newest contract this program reads, and so far the only one.
pub const VERSION: u32 = 5;
/// Of a folder, all files together.
pub const MOST: u64 = 2 * 1024 * 1024;
/// And how many, and how deep one may be.
pub const FILES: usize = 500;
pub const DEEP: usize = 8;
/// Mistakes that are told of one folder.
pub const MANY: usize = 20;

/// Whose a folder is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    /// It comes with Daedalus.
    Daedalus,
    /// Somebody put it in the home's `apps/`.
    Own,
}

/// Every folder of the roots.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Index {
    /// By ID, the ones that are whole.
    pub apps: BTreeMap<String, Entry>,
    pub groups: BTreeMap<String, GroupEntry>,
    /// Why the others are not here.
    pub problems: Vec<Problem>,
    /// The folders' names that are taken. A wrong folder keeps its own: another
    /// app never stands in its place.
    #[serde(skip)]
    ids: BTreeSet<String>,
    /// What the apps' versions, containers and secrets are called on a computer,
    /// and whose each is.
    #[serde(skip)]
    names: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub from: From,
    /// From its root: `notes`, or `tv/sonarr` in a group.
    pub folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub app: app::App,
    /// The name of its picture; the picture itself is not JSON.
    pub icon: &'static str,
    #[serde(skip)]
    pub picture: Vec<u8>,
    #[serde(skip)]
    pub dots: Dots,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<page::Page>,
    /// What is wrong with it: then it has none, and the app runs all the same.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_says: Vec<String>,
    /// What page.json takes of its samples.
    #[serde(skip)]
    pub shown: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions: Option<versions::Versions>,
    /// The texts `files` of app.json names, by the name in the folder.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
    /// The files under `code/`, and what code.json says of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub code: Vec<String>,
    #[serde(skip)]
    pub brings: Option<code::Code>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GroupEntry {
    pub from: From,
    pub folder: String,
    pub group: group::Group,
    pub icon: &'static str,
    #[serde(skip)]
    pub picture: Vec<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<page::Page>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub page_says: Vec<String>,
}

/// One folder that is not right, in one sentence.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    pub from: From,
    pub folder: String,
    pub says: String,
}

/// How many dots a picture is wide and high, and the small one.
pub const BIG: usize = 32;
pub const SMALL: usize = 20;

/// A picture in dots, as text (look/dots.ts).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Dots {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub big: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small: Option<String>,
}

/// `size` lines of `size`: `#` is ink, `.` is paper.
pub fn drawing(bytes: &[u8], size: usize) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let right = |l: &str| l.len() == size && l.bytes().all(|b| matches!(b, b'#' | b'.'));
    (text.lines().count() == size && text.lines().all(right)).then(|| text.into())
}

/// A folder's files, by their path in it.
pub type Tree = BTreeMap<String, Vec<u8>>;

/// One folder while it is read.
pub struct Reading<'a> {
    /// Its name.
    pub folder: &'a str,
    from: From,
    pub tree: &'a Tree,
    /// The folders in it, for a group.
    inside: &'a [String],
    pub said: Vec<String>,
    /// What is wrong with its page alone.
    page_said: Vec<String>,
    /// What the page takes of its samples.
    shown: Option<serde_json::Value>,
    app: Option<app::App>,
    group: Option<group::Group>,
    icon: Option<&'static str>,
    dots: Dots,
    page: Option<page::Page>,
    versions: Option<versions::Versions>,
    code: Option<code::Code>,
    /// It is for a newer Daedalus: nothing else about it is worth saying.
    newer: bool,
}

/// One kind of file. The first of `names` that is there is read.
pub struct Kind {
    pub names: &'static [&'static str],
    pub read: fn(&mut Reading),
    pub required: Option<&'static says::Sentence>,
    /// It is about the page: a mistake in it takes away only the boards.
    pub page: bool,
}

const PICTURE: Kind = Kind {
    names: &["icon.svg", "icon.png"],
    read: picture,
    required: Some(says::NO_PICTURE),
    page: false,
};
/// The same picture in dots, as our pages draw it (look/AGENTS.md), and the
/// small one. Without them a page draws the first letter of the name.
const DOTS: Kind = Kind {
    names: &["icon.dots.txt"],
    read: |r| r.dots.big = dots(r, "icon.dots.txt", BIG),
    required: None,
    page: false,
};
const SMALL_DOTS: Kind = Kind {
    names: &["icon.small.dots.txt"],
    read: |r| r.dots.small = dots(r, "icon.small.dots.txt", SMALL),
    required: None,
    page: false,
};
const PAGE: Kind = Kind {
    names: &["page.json"],
    read: page::read,
    required: None,
    page: true,
};
const README: Kind = Kind {
    names: &["README.md"],
    read: |r| texts(r, "README.md"),
    required: None,
    page: false,
};
/// What we know of it: traps, decisions, what waits. It may be there, and is
/// handed to nobody: no page, no phone, no website, no build.
const AGENTS: Kind = Kind {
    names: &["AGENTS.md"],
    read: |_| (),
    required: None,
    page: false,
};

/// All that is read of an app's folder. `app.json` is first: the others are
/// held against it.
pub const KINDS: &[Kind] = &[
    Kind {
        names: &["app.json"],
        read: app::read,
        required: Some(says::NO_APP),
        page: false,
    },
    PICTURE,
    DOTS,
    SMALL_DOTS,
    PAGE,
    Kind {
        names: &["files/"],
        read: |r| texts(r, "files/"),
        required: None,
        page: false,
    },
    Kind {
        names: &["samples/"],
        read: page::samples,
        required: None,
        page: true,
    },
    Kind {
        names: &["versions.json"],
        read: versions::read,
        required: None,
        page: false,
    },
    README,
    AGENTS,
    Kind {
        names: &["code/"],
        read: code::read,
        required: None,
        page: false,
    },
];

/// And of a group's.
pub const GROUP_KINDS: &[Kind] = &[
    Kind {
        names: &["group.json"],
        read: group::read,
        required: None,
        page: false,
    },
    PICTURE,
    DOTS,
    SMALL_DOTS,
    PAGE,
    README,
    AGENTS,
];

/// Every folder of a home. A name belongs to who had it first in it: `others`
/// are no folder, and `written` is what the home wrote down of each app
/// (`from` beside `enabled` in `site/modules.json`). So its own come before
/// ours. Nobody gets a name whose folder is gone: its data is still there.
pub fn home_of(
    others: Root,
    ours: Root,
    own: Vec<Root>,
    written: &BTreeMap<String, From>,
) -> Index {
    let of = |from| {
        let all = written.iter().filter(move |(_, f)| **f == from);
        all.map(|(id, _)| id.clone()).collect::<BTreeSet<_>>()
    };
    let theirs = of(From::Own);
    let (mut all, rest): (Vec<_>, Vec<_>) = own.into_iter().map(|r| r.parted(&theirs)).unzip();
    let gone = Root::reserved(theirs.iter().filter(|id| !all.iter().any(|r| r.has(id))));
    let not_ours = Root::reserved(of(From::Daedalus).iter().filter(|id| !ours.has(id)));
    all.insert(0, others);
    all.extend([gone, ours, not_ours]);
    all.extend(rest);
    walk(&all)
}

/// Reads every folder of every root. A name belongs to the first that has it.
pub fn walk(roots: &[Root]) -> Index {
    let mut index = Index::default();
    for root in roots {
        for (id, names) in &root.old {
            index.ids.insert(id.clone());
            index.claim(id, names);
        }
        for (name, found) in &root.folders {
            root::read(&mut index, root.from, name, found);
        }
    }
    index
}

impl Reading<'_> {
    fn new<'a>(folder: &'a str, from: From, tree: &'a Tree, inside: &'a [String]) -> Reading<'a> {
        Reading {
            folder,
            from,
            tree,
            inside,
            said: Vec::new(),
            page_said: Vec::new(),
            shown: None,
            app: None,
            group: None,
            icon: None,
            dots: Dots::default(),
            page: None,
            versions: None,
            code: None,
            newer: false,
        }
    }

    /// Every file once, by the table.
    fn through(&mut self, kinds: &[Kind]) {
        let tree = self.tree;
        let mut tops: Vec<&str> = tree
            .keys()
            .map(|f| f.split_inclusive('/').next().unwrap_or(f))
            .collect();
        tops.dedup();
        for top in &tops {
            if !kinds.iter().any(|k| k.names.contains(top)) {
                let gaps: [(&str, &dyn std::fmt::Display); 2] =
                    [("folder", &self.folder), ("file", top)];
                self.said.push(says::UNKNOWN_FILE.with(&gaps));
            }
        }
        for file in tree.keys().filter(|f| !chars::part(f)) {
            let gaps: [(&str, &dyn std::fmt::Display); 2] =
                [("folder", &self.folder), ("file", file)];
            self.said.push(says::FILE_NAME.with(&gaps));
        }
        for kind in kinds {
            if kind.names.iter().any(|n| tops.contains(n)) {
                let before = self.said.len();
                (kind.read)(self);
                if kind.page {
                    self.page_said.extend(self.said.drain(before..));
                }
            } else if let Some(why) = kind.required {
                self.said.push(why.with(&[("folder", &self.folder)]));
            }
            if self.newer {
                return;
            }
        }
        if !self.page_said.is_empty() {
            (self.page, self.shown) = (None, None);
        }
        if !self.said.is_empty() {
            // The app does not run, so all of it is one list.
            self.said.append(&mut self.page_said);
        }
        for said in [&mut self.said, &mut self.page_said] {
            if said.len() > MANY {
                said.truncate(MANY);
                said.push(says::MORE.with(&[("folder", &self.folder)]));
            }
        }
    }

    /// A file of the folder as strict types.
    fn document<T: DeserializeOwned>(&mut self, file: &str) -> Option<T> {
        let at = At::file(self.folder, file);
        let value = json::parse(&at, &self.tree[file], &mut self.said)?;
        // First, so that a newer file is called that and not a bad word.
        let is = value["version"].as_u64();
        if matches!(file, "app.json" | "group.json") {
            if let Some(version) = is.filter(|v| *v > VERSION.into()) {
                self.newer = true;
                self.said = vec![says::NEWER.with(&[
                    ("folder", &self.folder),
                    ("version", &version),
                    ("newest", &VERSION),
                ])];
                return None;
            }
            if is.is_some_and(|v| v < VERSION.into()) {
                let gaps: [(&str, &dyn std::fmt::Display); 2] =
                    [("at", &at.to(&["version"])), ("kind", &VERSION)];
                self.said.push(says::NOT_A.with(&gaps));
            }
        }
        // Only the text of a file has more than one line.
        let lines: fn(&[String]) -> bool =
            |at| matches!(at, [files, _, text] if files == "files" && text == "text");
        json::seen(&at, &value, lines, &mut self.said);
        json::read(&at, value, &mut self.said)
    }

    /// A file of the folder, where it is there and is text.
    fn text(&self, file: &str) -> Option<String> {
        String::from_utf8(self.tree.get(file)?.clone()).ok()
    }

    /// It is ours, and brings code.
    fn brings_code(&self) -> bool {
        self.from == From::Daedalus && self.tree.keys().any(|f| f.starts_with("code/"))
    }
}

fn picture(r: &mut Reading) {
    let (name, right): (_, fn(&[u8]) -> bool) = match r.tree.contains_key("icon.svg") {
        true => ("icon.svg", |b| {
            std::str::from_utf8(b).is_ok_and(|t| t.contains("<svg"))
        }),
        false => ("icon.png", |b| b.starts_with(b"\x89PNG\r\n")),
    };
    if !right(&r.tree[name]) {
        let at = At::file(r.folder, name);
        r.said.push(says::NOT_A_PICTURE.with(&[("at", &at)]));
    }
    r.icon = Some(name);
}

fn dots(r: &mut Reading, name: &str, size: usize) -> Option<String> {
    let drawn = drawing(&r.tree[name], size);
    if drawn.is_none() {
        let at = At::file(r.folder, name);
        r.said.push(says::NOT_A_PICTURE.with(&[("at", &at)]));
    }
    drawn
}

/// Texts that are only held against the others' words, or read by people.
fn texts(r: &mut Reading, of: &str) {
    for (file, bytes) in r.tree.iter().filter(|(f, _)| f.starts_with(of)) {
        if !std::str::from_utf8(bytes).is_ok_and(|t| chars::seen(t, true)) {
            let at = At::file(r.folder, file);
            r.said.push(says::NOT_TEXT.with(&[("at", &at)]));
        }
    }
}
