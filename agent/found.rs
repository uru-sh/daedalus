//! What the build of a crate does with the code that apps bring: each app's
//! folder is found by the file that is there, so no crate names an app. It is
//! `nix/modules/<id>/code/<file>`, or `<id>/<file>` for one that is not a
//! folder with an app.json yet.

use std::path::{Path, PathBuf};

/// Writes `found.rs` where a build writes: a module for each app that has `file`,
/// and `list`, with `item` of each (`{}` is its module) by ID, then `last`.
pub fn write(modules: &str, file: &str, list: &str, item: &str, last: &str) {
    println!("cargo:rerun-if-changed={modules}");
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo")).join(modules);
    let mut all: Vec<(String, PathBuf)> = std::fs::read_dir(&root)
        .expect("the apps' folders")
        .filter_map(|entry| {
            let dir = entry.expect("an app's folder").path();
            let at = [dir.join("code").join(file), dir.join(file)];
            let id = dir.file_name()?.to_str()?.replace('-', "_");
            Some((id, at.into_iter().find(|f| f.is_file())?))
        })
        .collect();
    all.sort();
    // A package that forgets the folders would build a home without them.
    assert!(
        !all.is_empty(),
        "no app under {} has {file}",
        root.display()
    );
    let mut text = String::new();
    for (id, at) in &all {
        text += &format!("#[path = {at:?}]\npub mod {id};\n");
    }
    let items: Vec<_> = all.iter().map(|(id, _)| item.replace("{}", id)).collect();
    text += &format!("{list} = &[{}, {last}];\n", items.join(", "));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo"));
    std::fs::write(Path::new(&out).join("found.rs"), text).expect("found.rs");
}
