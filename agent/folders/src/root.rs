//! Where folders are: on a disk, or packed into the program. Both come out as
//! the same names and bytes, so what a folder says does not depend on it.

use crate::says;
use crate::{walk, Entry, From, GroupEntry, Index, Problem, Reading, Tree};
use crate::{GROUP_KINDS, KINDS, MOST};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A place with folders in it.
#[derive(Clone, Debug)]
pub struct Root {
    pub(crate) from: From,
    pub(crate) folders: BTreeMap<String, Found>,
    /// Names that are taken by what the reader before this one reads (17.10).
    pub(crate) old: BTreeSet<String>,
}

/// One folder, before anybody looks at what the files say.
#[derive(Clone, Debug, Default)]
pub(crate) struct Found {
    tree: Tree,
    /// The folders in it, where it is a group.
    inside: BTreeMap<String, Found>,
    /// What went wrong while it was taken in.
    said: Vec<String>,
}

impl Root {
    /// The folders of `at`. One that is not there has none.
    pub fn on_disk(from: From, at: &Path) -> Self {
        let (mut folders, mut old) = (BTreeMap::new(), BTreeSet::new());
        for (name, dir) in listed(at) {
            let link = std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_symlink());
            if !link && !dir.is_dir() {
                continue;
            }
            if !link && is_old(|file| dir.join(file).exists()) {
                old.insert(name);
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
            old: BTreeSet::new(),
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
            old: old.into_keys().collect(),
        }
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
        if dir.join("group.json").exists() {
            for (file, path) in listed(dir) {
                let real = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir());
                if real {
                    found
                        .inside
                        .insert(file.clone(), Self::on_disk(&file, &path));
                } else {
                    found.take(name, &path, &file, &mut 0);
                }
            }
            return found;
        }
        let mut size = 0;
        found.take(name, dir, "", &mut size);
        if size > MOST {
            // Half of it is not a folder to judge.
            found.tree.clear();
        }
        found
    }

    /// `path`, which is `file` in the folder, and all under it.
    fn take(&mut self, name: &str, path: &Path, file: &str, size: &mut u64) {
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
        } else if is.is_dir() {
            for (inside, path) in listed(path) {
                let slash = if file.is_empty() { "" } else { "/" };
                self.take(name, &path, &format!("{file}{slash}{inside}"), size);
            }
        } else if is.is_file() {
            *size += is.len();
            if *size > MOST {
                let why = says::TOO_BIG.with(&[("folder", &name)]);
                if !self.said.contains(&why) {
                    self.said.push(why);
                }
                return;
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

/// One folder into the index: whole, or its sentences.
pub(crate) fn read(index: &mut Index, from: From, name: &str, found: &Found) {
    if !found.tree.contains_key("group.json") {
        return app(index, from, name, None, found);
    }
    let there: Vec<String> = found.inside.keys().cloned().collect();
    let mut r = Reading::new(name, from, &found.tree, &there);
    r.said.extend(found.said.iter().cloned());
    r.through(GROUP_KINDS);
    if r.said.is_empty() && index.has(name) {
        r.said.push(says::TAKEN.with(&[("id", &name)]));
    }
    let Reading {
        said,
        group,
        icon,
        page,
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
            };
            index.groups.insert(name.into(), entry);
        }
        _ => index.say(from, name, said),
    }
    // Its apps are complete without it, so a wrong group stops none of them.
    for (inside, found) in &found.inside {
        if found.tree.contains_key("group.json") {
            let why = says::GROUP_IN_GROUP.with(&[("folder", inside)]);
            index.say(from, &format!("{name}/{inside}"), vec![why]);
        } else {
            app(index, from, inside, Some(name), found);
        }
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
    if r.said.is_empty() && index.has(name) {
        r.said.push(says::TAKEN.with(&[("id", &name)]));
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
        page,
        versions,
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
        page,
        versions,
        files,
        code,
    };
    index.apps.insert(name.into(), entry);
}

impl Index {
    fn has(&self, id: &str) -> bool {
        self.apps.contains_key(id) || self.groups.contains_key(id) || self.old.contains(id)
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
