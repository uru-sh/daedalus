//! Where folders are: on a disk, or packed into the program. Both come out as
//! the same names and bytes, so what a folder says does not depend on it.

use crate::app::{part_name, App};
use crate::says;
use crate::{walk, Entry, From, GroupEntry, Index, Problem, Reading, Tree};
use crate::{DEEP, FILES, GROUP_KINDS, KINDS, MOST};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A place with folders in it.
#[derive(Clone, Debug)]
pub struct Root {
    pub(crate) from: From,
    pub(crate) folders: BTreeMap<String, Found>,
    /// Names that are taken by what the reader before this one reads, each with
    /// what it calls its containers and versions (17.10).
    pub(crate) old: BTreeMap<String, BTreeSet<String>>,
}

/// One folder, before anybody looks at what the files say.
#[derive(Clone, Debug, Default)]
pub(crate) struct Found {
    tree: Tree,
    group: bool,
    /// The folders in it, where it is a group.
    inside: BTreeMap<String, Found>,
    /// What went wrong while it was taken in.
    said: Vec<String>,
}

/// What was taken in so far.
#[derive(Default)]
struct Taken {
    bytes: u64,
    files: usize,
    /// It is more than a folder may be, and nothing more is looked at.
    over: bool,
}

impl Root {
    /// The folders of `at`. One that is not there has none.
    pub fn on_disk(from: From, at: &Path) -> Self {
        let (mut folders, mut old) = (BTreeMap::new(), BTreeMap::new());
        for (name, dir) in listed(at) {
            let link = std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_symlink());
            if !link && !dir.is_dir() {
                continue;
            }
            if !link && is_old(|file| dir.join(file).exists()) {
                let file = std::fs::read(dir.join("module.json"));
                let names = old_names(&name, &old_file(&file.unwrap_or_default()));
                old.insert(name, names);
            } else {
                folders.insert(name.clone(), Found::on_disk(&name, &dir));
            }
        }
        Self { from, folders, old }
    }

    /// One folder alone, wherever it is.
    pub fn of(from: From, dir: &Path) -> Self {
        let whole = std::path::absolute(dir).unwrap_or_else(|_| dir.into());
        let name = whole.file_name().unwrap_or_default().to_string_lossy();
        let found = Found::on_disk(&name, &whole);
        Self {
            from,
            folders: BTreeMap::from([(name.into_owned(), found)]),
            old: BTreeMap::new(),
        }
    }

    /// What `build.rs` put in the program: `notes/app.json` and its bytes.
    pub fn packed(from: From, files: Tree) -> Self {
        let mut trees: BTreeMap<String, Tree> = BTreeMap::new();
        for (path, bytes) in files {
            if let Some((folder, file)) = path.split_once('/') {
                let tree = trees.entry(folder.into()).or_default();
                tree.insert(file.into(), bytes);
            }
        }
        let (old, new): (BTreeMap<_, _>, BTreeMap<_, _>) = trees
            .into_iter()
            .partition(|(_, t)| is_old(|file| t.contains_key(file)));
        Self {
            from,
            folders: new.into_iter().map(|(n, t)| (n, Found::whole(t))).collect(),
            old: old
                .into_iter()
                .map(|(id, t)| (id.clone(), old_names(&id, &old_file(&t["module.json"]))))
                .collect(),
        }
    }

    /// The apps of a home that are no folder: `all` is what each is, by its ID.
    pub fn others(all: &BTreeMap<String, Value>) -> Self {
        Self {
            from: From::Own,
            folders: BTreeMap::new(),
            old: all
                .iter()
                .map(|(id, m)| (id.clone(), old_names(id, m)))
                .collect(),
        }
    }

    /// Without a folder, and nobody else may have them.
    pub(crate) fn reserved<'a>(ids: impl Iterator<Item = &'a String>) -> Self {
        let mut all = Self::others(&BTreeMap::new());
        all.old = ids
            .map(|id| (id.clone(), BTreeSet::from([id.clone()])))
            .collect();
        all
    }

    /// The folders of these apps, a group whole, and the others.
    pub(crate) fn parted(self, ids: &BTreeSet<String>) -> (Self, Self) {
        let from = self.from;
        let (first, rest) = self.folders.into_iter().partition(|(name, f)| {
            ids.contains(name) || f.inside.keys().any(|id| ids.contains(id))
        });
        let of = |folders, old| Self { from, folders, old };
        (of(first, BTreeMap::new()), of(rest, self.old))
    }

    pub(crate) fn has(&self, id: &str) -> bool {
        let mut inside = self.folders.values().flat_map(|f| f.inside.keys());
        self.folders.contains_key(id) || self.old.contains_key(id) || inside.any(|i| i == id)
    }

    pub fn walk(self) -> Index {
        walk(&[self])
    }
}

/// A folder with only the old `module.json` is not for this reader, and goes
/// with the one before it (17.10).
fn is_old(has: impl Fn(&str) -> bool) -> bool {
    has("module.json") && !has("app.json")
}

fn old_file(file: &[u8]) -> Value {
    serde_json::from_slice(file).unwrap_or_default()
}

/// What such a folder calls its containers, its versions, its pages and the
/// notes of a release. One with code of its own names its containers itself.
fn old_names(id: &str, m: &Value) -> BTreeSet<String> {
    let all = |of: &str| m[of].as_object().into_iter().flatten();
    let runs = all("runs").map(|(run, _)| match m.get("native") {
        None => part_name(id, run),
        Some(_) => run.clone(),
    });
    let pins = all("components").filter_map(|(_, c)| c["pin"].as_str().map(Into::into));
    let notes = m["updates"]["releases"].as_object().into_iter().flatten();
    let notes = notes.map(|(name, _)| name.clone());
    let pages = m["faces"]["pages"].as_object().into_iter().flatten();
    let pages = pages.map(|(key, p)| page_name(p["category"].as_str().unwrap_or_default(), key));
    let names = runs.chain(pins).chain(notes).chain(pages);
    names.chain([id.into()]).collect()
}

/// What an app's versions, containers, secrets and page are called.
fn names_of(app: &App) -> BTreeSet<String> {
    let parts = app.things.keys().chain(app.runs.keys());
    let parts = parts.map(|own| part_name(&app.id, own));
    // A sealed secret is a file of this name, and of no container.
    let secrets = app.secrets.keys().map(|s| secret_name(&app.id, s));
    let page = page_name(app.category.rail(), &app.id);
    parts.chain(secrets).chain([page, app.id.clone()]).collect()
}
fn secret_name(app: &str, own: &str) -> String {
    format!("{SECRET}{app}-{own}")
}
/// A page is one of its place in the menu, and of no container.
fn page_name(rail: &str, key: &str) -> String {
    format!("{PAGE}{rail}/{key}")
}
const SECRET: &str = "the secret ";
const PAGE: &str = "the page ";

/// The names that are the home's own: its duties, which stand beside the apps in
/// its plan, and its builds. What else runs in a home is compared where it is
/// known (nix/lib/manifest/others.nix).
const OWN: [&str; 3] = ["builds", "settings", "sign-in"];

/// By name, without the ones that begin with a dot.
fn listed(dir: &Path) -> Vec<(String, std::path::PathBuf)> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let named = all.map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()));
    let mut all: Vec<_> = named.filter(|(name, _)| !name.starts_with('.')).collect();
    all.sort();
    all
}

impl Found {
    fn on_disk(name: &str, dir: &Path) -> Self {
        let mut found = Self::default();
        if std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_symlink()) {
            found
                .said
                .push(says::LINK.with(&[("folder", &name), ("file", &name)]));
            return found;
        }
        let mut taken = Taken::default();
        if dir.join("group.json").exists() {
            found.group = true;
            for (file, path) in listed(dir) {
                let real = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
                if real {
                    found
                        .inside
                        .insert(file.clone(), Self::on_disk(&file, &path));
                } else {
                    found.take(name, &path, &file, 1, &mut taken);
                }
            }
        } else {
            found.take(name, dir, "", 0, &mut taken);
        }
        if taken.over {
            // Half of it is not a folder to judge.
            found.tree.clear();
        }
        found
    }

    /// `path`, which is `file` in the folder, and all under it.
    fn take(&mut self, name: &str, path: &Path, file: &str, deep: usize, taken: &mut Taken) {
        if taken.over {
            return;
        }
        let unreadable = |why: &std::io::Error| {
            says::UNREADABLE.with(&[("folder", &name), ("file", &file), ("why", &why.kind())])
        };
        let is = match std::fs::symlink_metadata(path) {
            Ok(is) => is,
            Err(why) => return self.said.push(unreadable(&why)),
        };
        if is.is_symlink() {
            self.said
                .push(says::LINK.with(&[("folder", &name), ("file", &file)]));
            return;
        }
        taken.files += usize::from(is.is_file());
        if deep > DEEP || taken.files > FILES {
            taken.over = true;
            return self.said.push(says::TOO_MANY.with(&[("folder", &name)]));
        }
        if is.is_dir() {
            for (inside, path) in listed(path) {
                let slash = if file.is_empty() { "" } else { "/" };
                self.take(
                    name,
                    &path,
                    &format!("{file}{slash}{inside}"),
                    deep + 1,
                    taken,
                );
            }
        } else if is.is_file() {
            taken.bytes += is.len();
            if taken.bytes > MOST {
                taken.over = true;
                return self.said.push(says::TOO_BIG.with(&[("folder", &name)]));
            }
            match std::fs::read(path) {
                Ok(bytes) => {
                    self.tree.insert(file.into(), bytes);
                }
                Err(why) => self.said.push(unreadable(&why)),
            }
        } else {
            // A socket or a device is not a file to read.
            self.said
                .push(says::UNKNOWN_FILE.with(&[("folder", &name), ("file", &file)]));
        }
    }

    fn whole(tree: Tree) -> Self {
        let mut found = Self::default();
        if !tree.contains_key("group.json") {
            found.tree = tree;
            return found;
        }
        found.group = true;
        let mut inside: BTreeMap<String, Tree> = BTreeMap::new();
        for (path, bytes) in tree {
            match path.split_once('/') {
                Some((folder, file)) => {
                    let tree = inside.entry(folder.into()).or_default();
                    tree.insert(file.into(), bytes);
                }
                None => {
                    found.tree.insert(path, bytes);
                }
            }
        }
        found.inside = inside
            .into_iter()
            .map(|(name, tree)| (name, Self::whole(tree)))
            .collect();
        found
    }
}

/// One folder into the index: whole, or its sentences. Either way its name is
/// taken.
pub(crate) fn read(index: &mut Index, from: From, name: &str, found: &Found) {
    if !found.group {
        return app(index, from, name, None, found);
    }
    let there: Vec<String> = found.inside.keys().cloned().collect();
    let mut r = Reading::new(name, from, &found.tree, &there);
    r.said.extend(found.said.iter().cloned());
    if !found.tree.is_empty() {
        r.through(GROUP_KINDS);
    }
    if !index.ids.insert(name.into()) {
        r.said.push(taken(from, name));
    }
    let Reading {
        said,
        group,
        icon,
        page,
        page_said,
        ..
    } = r;
    match (said.is_empty(), group, icon) {
        (true, Some(group), Some(icon)) => {
            let entry = GroupEntry {
                from,
                folder: name.into(),
                group,
                icon,
                picture: found.tree[icon].clone(),
                page,
                page_says: page_said,
            };
            index.groups.insert(name.into(), entry);
        }
        _ => index.say(from, name, said),
    }
    // Its apps are complete without it, so a wrong group stops none of them.
    for (inside, found) in &found.inside {
        if found.group {
            let why = says::GROUP_IN_GROUP.with(&[("folder", inside)]);
            index.say(from, &format!("{name}/{inside}"), vec![why]);
        } else {
            app(index, from, inside, Some(name), found);
        }
    }
}

/// Somebody here had this name first.
fn taken(from: From, id: &str) -> String {
    match from {
        From::Own => says::TAKEN.with(&[("id", &id)]),
        From::Daedalus => says::WAITS.with(&[("id", &id), ("name", &id)]),
    }
}

fn app(index: &mut Index, from: From, name: &str, group: Option<&str>, found: &Found) {
    let folder = group.map_or(name.to_owned(), |g| format!("{g}/{name}"));
    let mut r = Reading::new(name, from, &found.tree, &[]);
    r.said.extend(found.said.iter().cloned());
    // Nothing of a folder that is a link was read, so nothing is missing.
    if !found.tree.is_empty() || found.said.is_empty() {
        r.through(KINDS);
    }
    if !index.ids.insert(name.into()) {
        r.said.push(taken(from, name));
    } else if OWN.contains(&name) {
        r.said
            .push(says::CORE.with(&[("folder", &folder), ("id", &name)]));
    } else if let Some(app) = r.app.as_ref().filter(|_| r.said.is_empty()) {
        let names = names_of(app);
        r.said.extend(index.meets(from, &folder, name, &names));
        if r.said.is_empty() {
            index.claim(name, &names);
        }
    }
    let named = |f: &String, of: &str| f.starts_with(of);
    let files = r
        .tree
        .keys()
        .filter(|f| named(f, "files/"))
        .filter_map(|f| Some((f.clone(), r.text(f)?)))
        .collect();
    let code = r.tree.keys().filter(|f| named(f, "code/"));
    let code = code.cloned().collect();
    let Reading {
        said,
        app,
        icon,
        dots,
        page,
        page_said,
        shown,
        versions,
        code: brings,
        ..
    } = r;
    let (true, Some(app), Some(icon)) = (said.is_empty(), app, icon) else {
        return index.say(from, &folder, said);
    };
    let entry = Entry {
        from,
        folder,
        group: group.map(Into::into),
        app,
        icon,
        picture: found.tree[icon].clone(),
        dots,
        page,
        page_says: page_said,
        shown,
        versions,
        files,
        code,
        brings,
    };
    index.apps.insert(name.into(), entry);
}

impl Index {
    pub(crate) fn claim(&mut self, id: &str, names: &BTreeSet<String>) {
        for name in names {
            self.names.insert(name.clone(), id.into());
        }
    }
    /// The first of `names` that something else has.
    fn meets(
        &self,
        from: From,
        folder: &str,
        id: &str,
        names: &BTreeSet<String>,
    ) -> Option<String> {
        names.iter().find_map(|name| {
            let whose = match self.names.get(name) {
                Some(id) if id == name => format!("the app {id}"),
                Some(id) if name.starts_with(PAGE) => format!("a page of {id}"),
                Some(id) if name.starts_with(SECRET) => format!("a secret of {id}"),
                Some(id) => format!("a part of {id}"),
                None => return None,
            };
            let page = name.strip_prefix(PAGE).and_then(|p| p.rsplit('/').next());
            let name = page.or(name.strip_prefix(SECRET)).unwrap_or(name);
            if from == From::Daedalus {
                return Some(says::WAITS.with(&[("id", &id), ("name", &name)]));
            }
            let gaps: [(&str, &dyn std::fmt::Display); 3] =
                [("folder", &folder), ("name", &name), ("what", &whose)];
            Some(says::MEETS.with(&gaps))
        })
    }
    /// What else is wrong with a folder.
    pub fn say(&mut self, from: From, folder: &str, said: Vec<String>) {
        self.problems.extend(said.into_iter().map(|says| Problem {
            from,
            folder: folder.into(),
            says,
        }));
    }
}
