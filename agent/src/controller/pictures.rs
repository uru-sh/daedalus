//! The pictures in dots a home brings itself (look/AGENTS.md): of the apps in
//! its own folders, and of any other app of it in `site/pictures/`, as
//! `<id>.dots.txt` and `<id>.small.dots.txt`. An app of the registry has no
//! folder, so that is its place.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use daedalus_folders::{drawing, Dots, From, Index, BIG, SMALL};

/// By ID. A name that is here is the home's own, so none of ours stands for it:
/// an own folder without a picture is here with nothing.
pub type Pictures = BTreeMap<String, Dots>;

/// More than any home has apps: nobody reads a folder of anything else.
const MOST: usize = 500;
/// The larger one, with a longer end to each line.
const BYTES: u64 = (BIG * (BIG + 2)) as u64;

/// What the pages are told.
pub fn pictures(site: &Path) -> Pictures {
    of(&super::folders::folders().index, site)
}

fn of(index: &Index, site: &Path) -> Pictures {
    let own = index.apps.values().filter(|e| e.from == From::Own);
    let mut all: Pictures = own.map(|e| (e.app.id.clone(), e.dots.clone())).collect();
    let (beside, _) = read(&site.join("pictures"));
    for (id, dots) in beside {
        let is = all.entry(id).or_default();
        // The folder's own comes first.
        is.big = is.big.take().or(dots.big);
        is.small = is.small.take().or(dots.small);
    }
    all
}

/// Says once which files are not what their names say; the others are used.
pub fn warn(site: &Path) {
    for file in read(&site.join("pictures")).1 {
        tracing::warn!(file, "this is not a picture in dots");
    }
}

fn read(dir: &Path) -> (Pictures, Vec<String>) {
    let (mut all, mut wrong) = (Pictures::new(), Vec::new());
    // No site said is no folder, not one beside the program.
    let files = dir.is_absolute().then(|| fs::read_dir(dir).ok()).flatten();
    for file in files.into_iter().flatten().flatten().take(MOST) {
        let name = file.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(".dots.txt") else {
            continue;
        };
        let small = stem.strip_suffix(".small");
        let id = small.unwrap_or(stem);
        let size = if small.is_some() { SMALL } else { BIG };
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        // Not through a link, and not a pipe that never ends.
        let fits = file
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= BYTES);
        let drawn = (fits && !id.is_empty() && id.bytes().all(plain))
            .then(|| fs::read(file.path()).ok())
            .flatten()
            .and_then(|bytes| drawing(&bytes, size));
        let Some(drawn) = drawn else {
            wrong.push(name);
            continue;
        };
        let is = all.entry(id.to_owned()).or_default();
        *(if small.is_some() {
            &mut is.small
        } else {
            &mut is.big
        }) = Some(drawn);
    }
    (all, wrong)
}

#[cfg(test)]
mod tests {
    use super::*;
    use daedalus_folders::{walk, Root, Tree};

    fn square(ink: &str, size: usize) -> String {
        format!("{}\n", ink.repeat(size)).repeat(size)
    }

    /// The sample folder, as `id`, with the files `more`.
    fn index(from: From, id: &str, more: &[(&str, String)]) -> Index {
        let notes = concat!(env!("CARGO_MANIFEST_DIR"), "/../nix/tests/folders/notes");
        let app = fs::read_to_string(format!("{notes}/app.json")).unwrap();
        let mut tree = Tree::new();
        for name in ["icon.svg", "versions.json", "files/rules.txt"] {
            let bytes = fs::read(format!("{notes}/{name}")).unwrap();
            tree.insert(format!("{id}/{name}"), bytes);
        }
        let app = app.replacen("\"id\": \"notes\"", &format!("\"id\": \"{id}\""), 1);
        tree.insert(format!("{id}/app.json"), app.into_bytes());
        for (name, text) in more {
            tree.insert(format!("{id}/{name}"), text.clone().into_bytes());
        }
        let index = walk(&[Root::packed(from, tree)]);
        assert_eq!(index.problems, []);
        index
    }

    #[test]
    fn an_own_folder_brings_its_pictures_and_ours_are_not_told() {
        let nowhere = Path::new("/nowhere");
        let drawn = [
            ("icon.dots.txt", square("#", BIG)),
            ("icon.small.dots.txt", square(".", SMALL)),
        ];
        let all = of(&index(From::Own, "notes", &drawn), nowhere);
        let both = Dots {
            big: Some(square("#", BIG)),
            small: Some(square(".", SMALL)),
        };
        assert_eq!(all["notes"], both);
        // Without one it is told all the same, so that nobody else's stands for it.
        let none = of(&index(From::Own, "notes", &[]), nowhere);
        assert_eq!(serde_json::json!(none), serde_json::json!({"notes": {}}));
        assert!(of(&index(From::Daedalus, "notes", &drawn), nowhere).is_empty());
    }

    #[test]
    fn an_app_without_a_folder_has_its_own_in_the_site() {
        let site = std::env::temp_dir().join(format!("pictures-{}", crate::util::mint_id()));
        let dir = site.join("pictures");
        fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, text: String| fs::write(dir.join(name), text).unwrap();
        write("ledger.dots.txt", square("#", BIG));
        write("ledger.small.dots.txt", square("#", SMALL));
        write("notes.dots.txt", square("#", BIG));
        write("README.md", "not a picture".into());
        // Wrong ones: too small, too big, a name no app has, a link.
        write("wrong.dots.txt", square("#", SMALL));
        write("wrong.small.dots.txt", square("#", BIG));
        write("huge.dots.txt", square("#", 200));
        write("No Name.dots.txt", square("#", BIG));
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("ledger.dots.txt"), dir.join("link.dots.txt")).unwrap();

        let own = [("icon.dots.txt", square(".", BIG))];
        let all = of(&index(From::Own, "notes", &own), &site);
        assert_eq!(all.keys().collect::<Vec<_>>(), ["ledger", "notes"]);
        assert_eq!(all["ledger"].small, Some(square("#", SMALL)));
        assert_eq!(all["notes"].big, Some(square(".", BIG)), "the folder's");
        assert_eq!(read(&dir).1.len(), if cfg!(unix) { 5 } else { 4 });
        fs::remove_dir_all(&site).unwrap();
    }
}
