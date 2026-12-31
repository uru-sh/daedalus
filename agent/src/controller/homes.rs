//! The table of what lives on which computer: `homes.json` in the home's site,
//! one row for each app (Daedalus 1.0 card 18.6). Whoever asks where an app
//! lives reads it here, and Nix reads the same file for its own computer.
//!
//! ```json
//! {"version": 1, "rows": {"app/photos#web": {"computer": "1f0c…", "number": 2}}}
//! ```
//!
//! **A row** is named by the part its address opens (daedalus_plan::rows) and
//! says a computer by its ID, or `first` for the one that keeps the settings:
//! its key can change, the word stays true. An app without a row lives on the
//! first computer and never moved.
//!
//! **The number** rises when the computer changes and at nothing else, so what
//! an old copy says is known as old. It is never lower than what the computer
//! has: a table that was lost or put back goes on from there. A row is never
//! taken out: an app that comes back later goes on counting.
//!
//! **One writer**, `moves`. A table that cannot be read is written by nobody,
//! and nothing is put anywhere while it is so. On NixOS the site is in git and
//! root writes it (`site-file`, controller/api). A write can be cut between the
//! disk and git, so what is on the disk goes through the writer once more
//! before it is trusted (`finish`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use daedalus_plan::rows;
use serde::{Deserialize, Serialize};

use super::folders::folders;
use crate::list::step;
use crate::util::{write_atomic, Access, LockExt};

pub const FILE: &str = "homes.json";
/// The computer that keeps the settings.
pub const FIRST: &str = "first";
const VERSION: u32 = 1;
/// Who moved an app when no person did now.
pub const DAEDALUS: &str = "daedalus";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub computer: String,
    pub number: u32,
}

impl Default for Row {
    fn default() -> Self {
        Self {
            computer: FIRST.into(),
            number: 1,
        }
    }
}

impl Row {
    pub fn is_first(&self) -> bool {
        self.computer == FIRST
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    version: u32,
    rows: BTreeMap<String, Row>,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            version: VERSION,
            rows: BTreeMap::new(),
        }
    }
}

impl Table {
    pub fn read(text: &[u8]) -> Result<Self, String> {
        let table: Self = serde_json::from_slice(text).map_err(|e| e.to_string())?;
        if table.version != VERSION {
            return Err(format!("it is version {}", table.version));
        }
        let mut seen = BTreeSet::new();
        for (thing, row) in &table.rows {
            let app = rows::app_of(thing).ok_or(format!("{thing} is not a part of an app"))?;
            if row.number == 0 || row.computer.is_empty() {
                return Err(format!("the row of {thing} is not one"));
            }
            if !seen.insert(app) {
                return Err(format!("{app} has two rows"));
            }
        }
        Ok(table)
    }

    pub fn rows(&self) -> &BTreeMap<String, Row> {
        &self.rows
    }

    /// Where an app lives, whichever part its row is named by.
    pub fn of(&self, app: &str) -> Row {
        let mut its = self.rows.iter();
        let its = its.find(|(thing, _)| rows::app_of(thing) == Some(app));
        its.map(|(_, row)| row.clone()).unwrap_or_default()
    }

    /// The app lives on `computer` from now on, with the number `known` there or
    /// a higher one. False: it did already.
    fn moves(&mut self, app: &str, computer: &str, known: u32) -> bool {
        let was = self.of(app);
        let next = was.number + u32::from(was.computer != computer);
        let row = Row {
            computer: computer.into(),
            number: next.max(known),
        };
        if row == was {
            return false;
        }
        let mut names = self.rows.keys();
        let name = names.find(|thing| rows::app_of(thing) == Some(app));
        let name = name.cloned();
        let name = name.unwrap_or_else(|| thing(app));
        self.rows.insert(name, row);
        true
    }
}

/// The name of an app's row.
pub fn thing(app: &str) -> String {
    rows::app(app, part(app))
}

/// The part an app's row is named by. The files of an app say it; a name that
/// is not one of its parts still names the app.
fn part(app: &str) -> &str {
    folders().manifests.get(app).map_or(app, rows::main_part)
}

/// A new text for the file.
pub struct Write<'a> {
    pub path: &'a Path,
    /// Who moved it.
    pub by: &'a str,
    pub says: &'a str,
    /// The text it was made from; None where there was no file.
    pub was: Option<&'a [u8]>,
    pub text: String,
}
pub type Writer = fn(Write<'_>) -> Result<(), String>;

pub struct Homes {
    path: PathBuf,
    write: Writer,
    /// One write at a time; true once what is on the disk went through `write`.
    one: Mutex<bool>,
}

/// The file itself, where the home keeps its own site.
pub fn plainly(w: Write<'_>) -> Result<(), String> {
    write_atomic(w.path, w.text.as_bytes(), Access::Private).map_err(|e| e.to_string())
}

impl Homes {
    pub fn new(site: &Path, write: Writer) -> Arc<Self> {
        Arc::new(Self {
            path: site.join(FILE),
            write,
            one: Mutex::default(),
        })
    }

    fn text(&self) -> Result<Option<Vec<u8>>, String> {
        match std::fs::read(&self.path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(unread(&e.to_string())),
        }
    }

    /// The table as it is on the disk now.
    pub fn table(&self) -> Result<Table, String> {
        parse(self.text()?.as_deref())
    }

    /// A write that was cut is finished: on the disk, and in git where the site is.
    pub fn finish(&self) -> Result<(), String> {
        self.whole(&mut self.one.lock_ok()).map(|_| ())
    }

    fn whole(&self, whole: &mut bool) -> Result<(Option<Vec<u8>>, Table), String> {
        let was = self.text()?;
        let table = parse(was.as_deref())?;
        if let Some(text) = was.as_deref().filter(|_| !*whole) {
            (self.write)(Write {
                path: &self.path,
                by: DAEDALUS,
                says: "the write that was cut",
                was: Some(text),
                text: String::from_utf8_lossy(text).into_owned(),
            })
            .map_err(|e| format!("What lives on which computer is not written down yet: {e}."))?;
        }
        *whole = true;
        Ok((was, table))
    }

    /// `app` lives on `computer` from now on, whose copy has the number `known`
    /// (0: it has none): its row, on the disk when this returns. Nothing is
    /// written where that is so already.
    pub fn moves(&self, app: &str, computer: &str, known: u32, by: &str) -> Result<Row, String> {
        let mut whole = self.one.lock_ok();
        let (was, mut table) = self.whole(&mut whole)?;
        if table.moves(app, computer, known) {
            let text = serde_json::to_string_pretty(&table).map_err(|e| e.to_string())?;
            step();
            *whole = false;
            (self.write)(Write {
                path: &self.path,
                by,
                says: &format!("{app} lives on {computer}"),
                was: was.as_deref(),
                text: text + "\n",
            })
            .map_err(|e| format!("Where {app} lives was not written down: {e}."))?;
            *whole = true;
            step();
            tracing::info!(app, computer, by, "homes: moved");
        }
        Ok(table.of(app))
    }
}

fn parse(text: Option<&[u8]>) -> Result<Table, String> {
    let Some(text) = text else {
        return Ok(Table::default());
    };
    Table::read(text).map_err(|e| unread(&e))
}

fn unread(why: &str) -> String {
    format!("What lives on which computer ({FILE}) cannot be read, so nothing is changed: {why}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("daedalus-homes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn row(computer: &str, number: u32) -> Row {
        Row {
            computer: computer.into(),
            number,
        }
    }

    #[test]
    fn the_number_rises_when_an_app_moves_and_at_nothing_else() {
        let dir = at("number");
        let homes = Homes::new(&dir, plainly);
        assert_eq!(homes.table().unwrap().of("photos"), row(FIRST, 1));
        // Said to be where it is: no row, and no file.
        assert_eq!(
            homes.moves("photos", FIRST, 0, "ada").unwrap(),
            row(FIRST, 1)
        );
        assert!(!dir.join(FILE).exists());
        for (to, number) in [
            ("aa", 2),
            ("aa", 2),
            ("bb", 3),
            (FIRST, 4),
            (FIRST, 4),
            ("aa", 5),
        ] {
            assert_eq!(
                homes.moves("photos", to, 0, "ada").unwrap(),
                row(to, number)
            );
            // Another one, that opens the same folder.
            let again = Homes::new(&dir, plainly).table().unwrap();
            assert_eq!(again.of("photos"), row(to, number));
        }
        assert_eq!(homes.table().unwrap().of("notes"), row(FIRST, 1));
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.contains("\"app/photos#photos\""), "{text}");
    }

    /// The part the address of an app opens, as its files say.
    #[test]
    fn a_row_is_named_by_the_part_with_the_page() {
        let mut all = folders().manifests.iter();
        let Some((id, its)) = all.find(|(id, m)| rows::main_part(m) != **id) else {
            return;
        };
        let homes = Homes::new(&at("part"), plainly);
        homes.moves(id, "aa", 0, "ada").unwrap();
        let name = rows::app(id, rows::main_part(its));
        assert_eq!(homes.table().unwrap().rows()[&name], row("aa", 2));
    }

    /// A version of the app that names its parts otherwise keeps its row.
    #[test]
    fn a_row_keeps_its_name() {
        let dir = at("name");
        let rows = r#"{"version": 1, "rows": {"app/photos#old": {"computer": "aa", "number": 7}}}"#;
        std::fs::write(dir.join(FILE), rows).unwrap();
        let homes = Homes::new(&dir, plainly);
        homes.moves("photos", "bb", 0, "ada").unwrap();
        let table = homes.table().unwrap();
        assert_eq!(table.rows().len(), 1);
        assert_eq!(table.rows()["app/photos#old"], row("bb", 8));
    }

    /// A table that was lost or put back goes on from what the computer has.
    #[test]
    fn a_number_is_never_lower_than_the_copy_that_is_there() {
        let homes = Homes::new(&at("known"), plainly);
        for (to, known, number) in [
            ("aa", 7, 7),
            ("aa", 3, 7),
            ("bb", 3, 8),
            ("bb", 9, 9),
            (FIRST, 0, 10),
            (FIRST, 12, 12),
        ] {
            let now = homes.moves("photos", to, known, "ada").unwrap();
            assert_eq!(now, row(to, number));
        }
    }

    /// The power went between the disk and git: the row is on the disk alone.
    #[test]
    fn a_write_that_was_cut_is_finished_before_it_is_trusted() {
        static GIT: Mutex<(Vec<String>, bool)> = Mutex::new((Vec::new(), true));
        fn git(w: Write<'_>) -> Result<(), String> {
            let on_disk = std::fs::read(w.path).ok();
            assert_eq!(on_disk.as_deref(), w.was);
            std::fs::write(w.path, &w.text).unwrap();
            let mut git = GIT.lock_ok();
            if git.1 {
                return Err("the power went".into());
            }
            git.0.push(w.text);
            Ok(())
        }
        let dir = at("cut");
        let homes = Homes::new(&dir, git);
        let cut = |yes| GIT.lock_ok().1 = yes;
        let text = || std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(homes.moves("photos", "aa", 0, "ada").is_err());
        assert_eq!(homes.table().unwrap().of("photos"), row("aa", 2));
        // The same home, and one that starts.
        assert!(homes.moves("photos", "aa", 0, "ada").is_err());
        let homes = Homes::new(&dir, git);
        assert!(homes.moves("photos", "aa", 0, "ada").is_err());
        cut(false);
        let now = homes.moves("photos", "aa", 0, "ada").unwrap();
        assert_eq!(now, row("aa", 2));
        assert_eq!(GIT.lock_ok().0, [text()]);
        // Once is enough.
        homes.finish().unwrap();
        assert_eq!(GIT.lock_ok().0.len(), 1);
        Homes::new(&dir, git).finish().unwrap();
        assert_eq!(GIT.lock_ok().0, [text(), text()]);
    }

    /// Nix reads the same tables, and refuses the same (nix/tests/plan.nix).
    #[test]
    fn the_table_is_read_as_nix_reads_it() {
        let all = include_str!("../../../nix/tests/homes-tables.json");
        let all: serde_json::Value = serde_json::from_str(all).unwrap();
        let read = |t: &serde_json::Value| Table::read(t.to_string().as_bytes());
        for one in all["read"].as_array().unwrap() {
            let its = read(&one["table"]).unwrap().of("shelf");
            assert_eq!(format!("{} {}", its.computer, its.number), one["row"]);
        }
        for one in all["refused"].as_array().unwrap() {
            assert!(read(one).is_err(), "{one}");
        }
    }

    #[test]
    fn a_table_that_cannot_be_read_is_never_written() {
        let dir = at("unread");
        let homes = Homes::new(&dir, plainly);
        for text in ["{", "", r#"{"version": 2, "rows": {}}"#] {
            std::fs::write(dir.join(FILE), text).unwrap();
            let why = homes.moves("photos", "cc", 0, "ada").unwrap_err();
            assert!(why.contains("nothing is changed"), "{why}");
            assert!(homes.table().is_err());
            assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text);
        }
        // Nor is it taken for moved when the writer says no.
        std::fs::remove_file(dir.join(FILE)).unwrap();
        let no = Homes::new(&dir, |_| Err("an update runs".into()));
        assert!(no
            .moves("photos", "cc", 0, "ada")
            .unwrap_err()
            .contains("an update runs"));
        assert_eq!(no.table().unwrap().of("photos"), row(FIRST, 1));
    }
}
