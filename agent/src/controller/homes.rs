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
//! an old copy says is known as old. A row is never taken out: an app that
//! comes back later goes on counting.
//!
//! **One writer**, `moves`. A table that cannot be read is written by nobody,
//! and nothing is put anywhere while it is so. On NixOS the site is in git and
//! root writes it (`site-file`, controller/api).

use std::collections::BTreeMap;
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
        let mut seen = BTreeMap::new();
        for (thing, row) in &table.rows {
            let app = rows::app_of(thing).ok_or(format!("{thing} is not a part of an app"))?;
            if row.number == 0 || row.computer.is_empty() {
                return Err(format!("the row of {thing} is not one"));
            }
            if *seen.entry(app).or_insert(&row.computer) != &row.computer {
                return Err(format!("the parts of {app} are on two computers"));
            }
        }
        Ok(table)
    }

    pub fn rows(&self) -> &BTreeMap<String, Row> {
        &self.rows
    }

    /// Where an app lives, whichever part its row is named by.
    pub fn of(&self, app: &str) -> Row {
        let its = self.rows.iter();
        let its = its.filter(|(thing, _)| rows::app_of(thing) == Some(app));
        let row = its.map(|(_, row)| row).max_by_key(|row| row.number);
        row.cloned().unwrap_or_default()
    }

    /// The app lives on `computer` from now on. False: it did already.
    fn moves(&mut self, app: &str, computer: &str) -> bool {
        let was = self.of(app);
        if was.computer == computer {
            return false;
        }
        let row = Row {
            computer: computer.into(),
            number: was.number + 1,
        };
        let mut had = false;
        for (_, its) in self
            .rows
            .iter_mut()
            .filter(|(t, _)| rows::app_of(t) == Some(app))
        {
            *its = row.clone();
            had = true;
        }
        if !had {
            self.rows.insert(thing(app), row);
        }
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
    one: Mutex<()>,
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

    /// `app` lives on `computer` from now on: its row, on the disk when this
    /// returns. Nothing is written where it lives there already.
    pub fn moves(&self, app: &str, computer: &str, by: &str) -> Result<Row, String> {
        let _one = self.one.lock_ok();
        let was = self.text()?;
        let mut table = parse(was.as_deref())?;
        if table.moves(app, computer) {
            let text = serde_json::to_string_pretty(&table).map_err(|e| e.to_string())?;
            step();
            (self.write)(Write {
                path: &self.path,
                by,
                says: &format!("{app} lives on {computer}"),
                was: was.as_deref(),
                text: text + "\n",
            })
            .map_err(|e| format!("Where {app} lives was not written down: {e}."))?;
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
        assert_eq!(homes.moves("photos", FIRST, "ada").unwrap(), row(FIRST, 1));
        assert!(!dir.join(FILE).exists());
        for (to, number) in [
            ("aa", 2),
            ("aa", 2),
            ("bb", 3),
            (FIRST, 4),
            (FIRST, 4),
            ("aa", 5),
        ] {
            assert_eq!(homes.moves("photos", to, "ada").unwrap(), row(to, number));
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
        homes.moves(id, "aa", "ada").unwrap();
        let name = rows::app(id, rows::main_part(its));
        assert_eq!(homes.table().unwrap().rows()[&name], row("aa", 2));
    }

    /// A version of the app that names its parts otherwise keeps its row.
    #[test]
    fn a_row_keeps_its_name_and_its_parts_move_together() {
        let dir = at("parts");
        let rows = r#"{"version": 1, "rows": {
            "app/photos#old": {"computer": "aa", "number": 7},
            "app/photos#more": {"computer": "aa", "number": 3}}}"#;
        std::fs::write(dir.join(FILE), rows).unwrap();
        let homes = Homes::new(&dir, plainly);
        homes.moves("photos", "bb", "ada").unwrap();
        let table = homes.table().unwrap();
        assert_eq!(table.rows.len(), 2);
        assert!(table.rows.values().all(|r| r.computer == "bb"));
        assert_eq!(table.of("photos"), row("bb", 8));
    }

    #[test]
    fn a_table_that_cannot_be_read_is_never_written() {
        let dir = at("unread");
        let homes = Homes::new(&dir, plainly);
        for text in [
            "{",
            "",
            r#"{"version": 2, "rows": {}}"#,
            r#"{"version": 1, "rows": {}, "more": 1}"#,
            r#"{"version": 1, "rows": {"photos": {"computer": "aa", "number": 2}}}"#,
            r#"{"version": 1, "rows": {"app/photos#a": {"computer": "aa", "number": 0}}}"#,
            r#"{"version": 1, "rows": {"app/photos#a": {"computer": "aa", "number": 2},
                "app/photos#b": {"computer": "bb", "number": 2}}}"#,
        ] {
            std::fs::write(dir.join(FILE), text).unwrap();
            let why = homes.moves("photos", "cc", "ada").unwrap_err();
            assert!(why.contains("nothing is changed"), "{why}");
            assert!(homes.table().is_err());
            assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text);
        }
        // Nor is it taken for moved when the writer says no.
        std::fs::remove_file(dir.join(FILE)).unwrap();
        let no = Homes::new(&dir, |_| Err("an update runs".into()));
        assert!(no
            .moves("photos", "cc", "ada")
            .unwrap_err()
            .contains("an update runs"));
        assert_eq!(no.table().unwrap().of("photos"), row(FIRST, 1));
    }
}
