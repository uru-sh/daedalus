//! What a person brought to an app and nobody can make again: photos, films,
//! books. The app's folder says `library` of it (folders/src/app.rs `Keeps`).
//!
//! **Nothing here deletes one.** "Delete its data" takes all else an app kept
//! and leaves these, and says where they are. Installed again, the app finds
//! them. Only an empty one goes: nobody has anything in it. What deletes one is
//! asked for by that name: this one alone (left.rs), or everything of the apps
//! and Daedalus itself (`containers remove-all`, remove/).
//!
//! **Once a library, always one.** A folder is written down here before it is
//! made, and stays so whatever a later version of the app calls it. Of an app
//! that left before this was written down nobody knows which folders were
//! libraries, and they go with its data.

use std::collections::BTreeMap;
use std::time::Duration;

use daedalus_plan::document::{App, Folder, Kind};
use daedalus_plan::places::own_name;
use serde::{Deserialize, Serialize};

use super::render;
use super::runner::{words, Containers, Look, Machine};
use super::State;

/// How long the bytes of one are counted: without the number it is as good.
pub(super) const COUNT: Duration = Duration::from_secs(60);

/// By path.
pub type Libraries = BTreeMap<String, Library>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub app: String,
    /// The app's name, for when it is gone.
    pub name: String,
    /// The folder's name in the app.
    pub folder: String,
    /// All else the app kept was deleted: nothing of it binds the app to this
    /// computer any more.
    #[serde(default)]
    pub left: bool,
    /// A person asked to delete this too (left.rs).
    #[serde(default)]
    pub going: bool,
    /// Why not all of it was deleted, the last time that was asked.
    #[serde(default)]
    pub stays: Option<String>,
    /// The bytes in one that is left, counted when its app went: nobody puts
    /// anything in it after, and a Mac's Linux does not start to count again.
    #[serde(default)]
    pub size: Option<u64>,
}

impl State {
    /// Whether `app` has data here that was not deleted.
    pub fn keeps(&self, app: &str) -> bool {
        let of = self.folders.iter().filter(|(_, made)| made.app == app);
        let left = |path: &String| self.libraries.get(path).is_some_and(|l| l.left);
        of.into_iter().any(|(path, _)| !left(path))
    }

    /// The libraries of `app` in `dir`, or anywhere.
    pub(super) fn libraries_in(&self, app: &str, dir: Option<&str>) -> Vec<String> {
        let of = self.libraries.iter().filter(|(_, l)| l.app == app);
        let all = of.map(|(path, _)| path);
        let inside = |path: &&String| dir.is_none_or(|dir| render::overlap(path, dir));
        all.filter(inside).cloned().collect()
    }
}

/// The app's own, or a person's that is lent to it.
fn is_library(app: &str, f: &Folder) -> bool {
    f.kind == Kind::Library && (f.owner == app || f.person().is_some())
}

/// A name as `find -path` takes it, with no letter that means more there.
fn literal(path: &str) -> String {
    let mut all = String::new();
    for c in path.chars() {
        if "*?[]".contains(c) {
            all.push('\\');
        }
        all.push(c);
    }
    all
}

/// `podman` words that remove all in `dir` but `keep`, each in it: the folders
/// on the way to one stay, no link is followed, and no other disk is entered.
fn all_but(dir: &str, keep: &[String]) -> Vec<String> {
    let mut on_the_way: Vec<String> = Vec::new();
    for path in keep {
        let mut up = path.as_str();
        while let Some((over, _)) = up.rsplit_once('/').filter(|(o, _)| o.len() > dir.len()) {
            on_the_way.push(over.into());
            up = over;
        }
    }
    on_the_way.sort();
    on_the_way.dedup();
    let any = |paths: &[String]| {
        let mut all = vec!["(".to_string()];
        for (i, path) in paths.iter().enumerate() {
            if i > 0 {
                all.push("-o".into());
            }
            all.extend(["-path".into(), literal(path)]);
        }
        all.push(")".into());
        all
    };
    let mut args = words(&["unshare", "find", dir, "-xdev", "-mindepth", "1"]);
    args.extend(any(keep));
    args.extend(words(&["-prune", "-o"]));
    if !on_the_way.is_empty() {
        args.extend(any(&on_the_way));
        args.push("-o".into());
    }
    let gone = [
        "-prune",
        "-exec",
        "rm",
        "-rf",
        "--one-file-system",
        "--",
        "{}",
        "+",
    ];
    args.extend(words(&gone));
    args
}

impl<M: Machine> Containers<M> {
    /// Write down which folders of `app` are libraries, before any is made.
    pub(super) fn note_libraries(
        &mut self,
        id: &str,
        app: &App,
        places: &daedalus_plan::places::Places,
    ) -> Result<(), String> {
        let root = self.m.root();
        for (name, f) in app.folders.iter().filter(|(_, f)| is_library(id, f)) {
            let Ok(at) = daedalus_plan::places::find(&root, places, id, name, f) else {
                continue;
            };
            let library = Library {
                app: id.into(),
                name: app.name.clone(),
                folder: own_name(name).into(),
                left: false,
                going: false,
                stays: None,
                size: None,
            };
            self.state.libraries.insert(at.path, library);
        }
        self.save()
    }

    /// Everything in `dir` but the libraries of `app`. Those that hold nothing
    /// go too. True when one is left.
    pub(super) fn clear_around(
        &mut self,
        app: &str,
        dir: &str,
        limit: Duration,
    ) -> Result<bool, String> {
        let mut keep = Vec::new();
        for path in self.state.libraries_in(app, Some(dir)) {
            if !self.drop_empty(&path)? {
                keep.push(path);
            }
        }
        if keep.is_empty() {
            return Ok(false);
        }
        self.m
            .podman(&all_but(dir, &keep), None, limit)
            .map_err(|e| format!("not all of {dir} is gone: {e}"))?;
        let inside = format!("{dir}/");
        let kept = |at: &String| keep.contains(at);
        (self.state.folders).retain(|at, _| kept(at) || !at.starts_with(&inside));
        Ok(true)
    }

    /// A library in the Daedalus folder that nobody put anything in, gone. True
    /// when it is not there any more.
    pub(super) fn drop_empty(&mut self, path: &str) -> Result<bool, String> {
        let gone = match self.m.look(path) {
            Look::Nothing => true,
            // Refused while there is anything in it.
            Look::Folder => self.podman(&["unshare", "rmdir", "--", path]).is_ok(),
            Look::Other(_) => false,
        };
        if gone {
            self.state.folders.remove(path);
            self.state.libraries.remove(path);
        }
        Ok(gone)
    }

    /// All else `app` kept is gone.
    pub(super) fn libraries_stay(&mut self, app: &str) {
        for path in self.state.libraries_in(app, None) {
            let size = self.weigh(&path, COUNT).ok();
            if let Some(l) = self.state.libraries.get_mut(&path) {
                (l.left, l.size) = (true, size);
            }
        }
    }

    /// Where the libraries of `app` in the Daedalus folder are, a sentence each.
    pub(super) fn libraries_said(&self, app: &str) -> String {
        let root = self.m.root();
        let all = self.state.libraries_in(app, Some(&root));
        let said = |path: &String| {
            let (at, name) = (self.m.where_is(path), &self.state.libraries[path].folder);
            format!(" Daedalus never deletes what you brought to it: \"{name}\" stays {at}. Install it again and it is there.")
        };
        all.iter().map(said).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_is_told_by_the_names_of_what_stays() {
        let keep = ["/d/a/photos".to_string(), "/d/a/x [1]/b".into()];
        let args = all_but("/d/a", &keep).join(" ");
        assert_eq!(
            args,
            "unshare find /d/a -xdev -mindepth 1 \
             ( -path /d/a/photos -o -path /d/a/x \\[1\\]/b ) -prune -o \
             ( -path /d/a/x \\[1\\] ) -o \
             -prune -exec rm -rf --one-file-system -- {} +"
        );
    }

    /// The same words, by the `find` of this system.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_real_find_leaves_the_libraries_whole() {
        let dir = std::env::temp_dir().join(crate::util::mint_id());
        let root = dir.join("a*");
        let at = |p: &str| root.join(p);
        for p in [
            "photos/2026",
            "photos-old",
            "x/y/films",
            "x/y/rows",
            "x/rows",
            "rows",
        ] {
            std::fs::create_dir_all(at(p)).unwrap();
            std::fs::write(at(p).join("one"), p).unwrap();
        }
        std::fs::write(at("two\nlines"), "").unwrap();
        std::os::unix::fs::symlink(at("photos"), at("rows/link")).unwrap();
        std::os::unix::fs::symlink(at("photos"), at("link")).unwrap();
        let text = |p: &str| at(p).display().to_string();
        let args = all_but(
            &root.display().to_string(),
            &[text("photos"), text("x/y/films")],
        );
        let done = std::process::Command::new(&args[1])
            .args(&args[2..])
            .status()
            .unwrap();
        assert!(done.success());
        let mut left: Vec<String> = Vec::new();
        let mut todo = vec![root.clone()];
        while let Some(dir) = todo.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let path = e.unwrap().path();
                left.push(path.strip_prefix(&root).unwrap().display().to_string());
                if path.is_dir() {
                    todo.push(path);
                }
            }
        }
        left.sort();
        let all = [
            "photos",
            "photos/2026",
            "photos/2026/one",
            "x",
            "x/y",
            "x/y/films",
            "x/y/films/one",
        ];
        assert_eq!(left, all);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
