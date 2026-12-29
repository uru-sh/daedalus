//! The sample app of nix/tests/folders, and folders made from it.

use daedalus_folders::{From, Index, Root, Tree};
use serde_json::Value;
use std::path::Path;

pub const NOTES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../nix/tests/folders");

/// The files of the sample app, `app.json` and the others.
pub fn notes() -> Tree {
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
pub fn with(mut tree: Tree, file: &str, path: &str, value: Value) -> Tree {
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
pub fn app(path: &str, value: Value) -> Tree {
    with(notes(), "app.json", path, value)
}

pub fn read(from: From, folders: &[(&str, Tree)]) -> Index {
    let mut all = Tree::new();
    for (folder, tree) in folders {
        let files = tree.iter();
        all.extend(files.map(|(file, bytes)| (format!("{folder}/{file}"), bytes.clone())));
    }
    Root::packed(from, all).walk()
}
/// All that is wrong: with a folder, and with a page alone.
pub fn said(index: Index) -> Vec<String> {
    let folders = index.problems.into_iter().map(|p| p.says);
    let apps = index.apps.into_values().flat_map(|e| e.page_says);
    let groups = index.groups.into_values().flat_map(|g| g.page_says);
    folders.chain(apps).chain(groups).collect()
}
pub fn own(tree: Tree) -> Vec<String> {
    said(read(From::Own, &[("notes", tree)]))
}
