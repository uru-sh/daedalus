//! Two apps as they were once. What a plan is tested on is not the catalog's to
//! change, and either may leave it. Each has the picture of the test folder.

use daedalus_folders::{From, Index, Root, Tree};
use std::path::Path;

pub fn index() -> Index {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let picture = here.join("../../nix/tests/folders/notes/icon.svg");
    let picture = std::fs::read(picture).unwrap();
    let mut files = Tree::new();
    for folder in std::fs::read_dir(here.join("tests/folders")).unwrap() {
        let folder = folder.unwrap();
        if let Ok(app) = std::fs::read(folder.path().join("app.json")) {
            let id = folder.file_name().into_string().unwrap();
            files.insert(format!("{id}/app.json"), app);
            files.insert(format!("{id}/icon.svg"), picture.clone());
        }
    }
    Root::packed(From::Daedalus, files).walk()
}
