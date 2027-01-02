//! Every app this home knows, from its folder: the ones Daedalus comes with,
//! which the program carries (build.rs `folders`), and the home's own. They are
//! read once, when it starts. Nothing here or behind it knows an app by name.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use anyhow::{Context, Result};
use daedalus_folders::page::Board;
use daedalus_folders::{home_of, Entry, From, Index, Root, Tree};
use daedalus_pins::{List, FORMAT};
use daedalus_plan::folder;
use serde::Serialize;
use serde_json::Value;

/// `name length bytes` for each file, compressed.
static OURS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/folders.bin"));
/// Where the home's own are, as a PATH: `site/apps` of a home without NixOS
/// (home.rs), and on NixOS what it evaluated (stacks/daedalus/controller.nix).
pub const OWN: &str = "DAEDALUS_FOLDERS";
/// Said by a server whose apps share their networks (`fleet.ownNetworks` off):
/// nothing holds back one that says it needs no internet.
const SHARED: &str = "DAEDALUS_SHARED_NETWORKS";

pub struct Folders {
    pub index: Index,
    /// What the resolver reads for each, by ID.
    pub manifests: BTreeMap<String, Value>,
    /// What the folders say themselves of their versions, as the tested list
    /// says it of the others. It is never fetched, so it has no day.
    pub versions: Arc<List>,
    /// The apps share their networks here.
    shared: bool,
}

/// What a page needs to name an app: nothing of it is a secret.
#[derive(Clone, Debug, Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
    pub about: String,
    /// The place it stands in (contract, "category").
    pub category: String,
    /// Its name on the network, where it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// What this home does not do for it yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// What its page shows. The values come after (service/web/page_values.rs).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub boards: Vec<Board>,
}

pub fn folders() -> &'static Folders {
    static ALL: OnceLock<Folders> = OnceLock::new();
    ALL.get_or_init(|| {
        let own = std::env::var_os(OWN).unwrap_or_default();
        let site = std::env::var_os("DAEDALUS_CONTROLLER_SITE").unwrap_or_default();
        let written = written(site.as_ref()).unwrap_or_else(|why| {
            tracing::warn!(error = why, "whose the apps are");
            Written::new()
        });
        let mut all = Folders::read(std::env::split_paths(&own), &written);
        all.shared = std::env::var_os(SHARED).is_some();
        for p in &all.index.problems {
            tracing::warn!(folder = p.folder, "{}", p.says);
        }
        super::pictures::warn(site.as_ref());
        all
    })
}

/// Whose each app is, as this home wrote it down (contract, 9).
pub(crate) type Written = BTreeMap<String, From>;

/// NixOS has it in the site, and a home without it in its own record.
fn written(site: &std::path::Path) -> Result<Written, String> {
    let mut all = super::placed::whose(&crate::core::paths::data_dir())?;
    match std::fs::read(site.join("modules.json")) {
        Ok(text) => {
            let site = serde_json::from_slice(&text);
            all.extend(whose(&site.map_err(|e| format!("modules.json: {e}"))?));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("modules.json: {e}")),
    }
    Ok(all)
}

/// A word it does not know keeps ours away as well.
fn whose(site: &Value) -> Written {
    let all = site["modules"].as_object().into_iter().flatten();
    let whose = |(id, m): (&String, &Value)| match &m["from"] {
        Value::Null => None,
        from if *from == "daedalus" => Some((id.clone(), From::Daedalus)),
        _ => Some((id.clone(), From::Own)),
    };
    all.filter_map(whose).collect()
}

impl Folders {
    pub(crate) fn read(own: impl Iterator<Item = PathBuf>, written: &Written) -> Self {
        let ours = packed(OURS).expect("the folders this program carries");
        let own = own.filter(|at| at.is_absolute());
        let own = own.map(|at| Root::on_disk(From::Own, &at)).collect();
        let ours = Root::packed(From::Daedalus, ours);
        let mut index = home_of(Root::others(&BTreeMap::new()), ours, own, written);
        let manifests = folder::manifests(&mut index);
        let versions = List {
            format: FORMAT,
            made: String::new(),
            until: String::new(),
            things: index.apps.values().flat_map(folder::versions).collect(),
        };
        Self {
            index,
            manifests,
            versions: Arc::new(versions),
            shared: false,
        }
    }

    pub fn named(&self) -> Vec<Named> {
        let named = |e: &Entry| Named {
            id: e.app.id.clone(),
            name: e.app.name.clone(),
            about: e.app.about.clone(),
            category: e.app.category.rail().into(),
            host: None,
            says: self.says(e),
            boards: e.page.iter().flat_map(|p| p.boards.clone()).collect(),
        };
        self.index.apps.values().map(named).collect()
    }

    /// What this home does not do for an app of it, and that ours with the same
    /// name waits behind it.
    pub(crate) fn says(&self, e: &Entry) -> Vec<String> {
        let ours = self.index.problems.iter();
        let ours = ours.filter(|p| p.from == From::Daedalus && p.folder == e.app.id);
        let waits = ours.map(|p| p.says.clone());
        let open = self.shared.then(|| e.not_held("This home"));
        let open = open.into_iter().flatten();
        open.chain(e.not_yet()).chain(waits).collect()
    }

    /// An app's or a group's picture, and what kind it is.
    pub fn picture(&self, id: &str) -> Option<(&'static str, &[u8])> {
        let app = self.index.apps.get(id).map(|e| (e.icon, &e.picture));
        let group = || self.index.groups.get(id).map(|g| (g.icon, &g.picture));
        let (name, bytes) = app.or_else(group)?;
        let kind = match name.ends_with(".svg") {
            true => "image/svg+xml",
            false => "image/png",
        };
        Some((kind, bytes))
    }
}

fn packed(bytes: &[u8]) -> Result<Tree> {
    let mut from = flate2::read::GzDecoder::new(bytes);
    let mut files = Tree::new();
    while let Some(name) = super::home::pages::part(&mut from)? {
        let bytes = super::home::pages::part(&mut from)?.context("a file without its text")?;
        files.insert(String::from_utf8(name)?, bytes);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beside ours, a folder that nothing in this repository knows by name.
    pub(crate) fn unknown() -> Folders {
        let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../nix/tests/folders");
        Folders::read(std::iter::once(at.into()), &Written::new())
    }

    /// The word of a newer Daedalus is not taken for ours: its data may be theirs.
    #[test]
    fn a_word_it_does_not_know_keeps_ours_away() {
        let all = whose(&serde_json::json!({"modules": {
            "a": {"from": "daedalus"}, "b": {"from": "own"}, "c": {"from": "shop"}, "d": {},
        }}));
        let of = |id: &str| all.get(id).copied();
        assert_eq!([of("a"), of("b")], [Some(From::Daedalus), Some(From::Own)]);
        assert_eq!([of("c"), of("d")], [Some(From::Own), None]);
    }

    #[test]
    fn ours_are_carried_whole() {
        let carried = packed(OURS).unwrap();
        assert!(carried.keys().all(|name| !name.ends_with("AGENTS.md")));
        let all = Folders::read(std::iter::empty(), &Written::new());
        assert_eq!(all.index.problems, []);
        assert_eq!(all.manifests.len(), all.index.apps.len());
        for id in all.index.apps.keys() {
            assert!(!all.picture(id).unwrap().1.is_empty(), "{id}");
        }
    }

    /// The build finds the code of a folder by its files, and the reader by its
    /// code.json: one without the other is a page nothing answers.
    #[test]
    fn whose_code_is_told_is_in_this_build() {
        let all = Folders::read(std::iter::empty(), &Written::new())
            .index
            .apps;
        let told = all
            .values()
            .filter(|e| e.brings.is_some())
            .map(|e| e.app.id.as_str());
        let is = crate::integrations::ALL.iter();
        let is = is.filter(|i| matches!(i.manifest, crate::integrations::Manifest::Folder { .. }));
        assert_eq!(
            told.collect::<Vec<_>>(),
            is.map(|i| i.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_home_whose_apps_share_their_networks_says_what_it_does_not_hold_back() {
        let mut all = unknown();
        let mut notes = all.index.apps["notes"].clone();
        notes.app.runs.values_mut().for_each(|r| r.internet = false);
        let open = "Notes says it needs no internet. This home does not hold it back yet";
        assert!(!all.says(&notes).iter().any(|s| s == open));
        all.shared = true;
        assert!(all.says(&notes).iter().any(|s| s == open));
    }

    #[test]
    fn an_unknown_folder_has_its_name_and_its_picture() {
        let all = unknown();
        assert_eq!(all.index.problems, []);
        let named = all.named();
        let notes = named.iter().find(|n| n.id == "notes").unwrap();
        assert_eq!(notes.name, "Notes");
        let boards = serde_json::json!(notes)["boards"].clone();
        assert_eq!(boards[0]["facts"][0]["value"], "all.late");
        assert_eq!(all.picture("notes").unwrap().0, "image/svg+xml");
        assert!(all.picture("nobody").is_none());
    }
}
