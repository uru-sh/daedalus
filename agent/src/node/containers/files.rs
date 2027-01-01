//! The files of `<data>/containers`: the record of what runs, where folders
//! are, and the secrets with their notes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use daedalus_plan::kept;
use daedalus_plan::places::Places;

use super::state::Beside;
use super::{dir, Libraries, State};
use crate::util::{mint_id, write_atomic, Access};

const LIBRARIES: &str = "libraries.json";

pub fn load(dir: &Path) -> Result<State, String> {
    let state = match std::fs::read(dir.join("state.json")) {
        Ok(text) => State::read(&text).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    };
    let (state, keyed) = state.map_err(|e| {
        format!("the record of what runs here cannot be read, so nothing is touched: {e}")
    })?;
    let mut state = beside(dir, state, &keyed);
    state.libraries = libraries_at(dir)?;
    Ok(state)
}

/// Without it a library could be taken for what an app may lose, so one that
/// cannot be read stops everything, as the record itself does.
fn libraries_at(dir: &Path) -> Result<Libraries, String> {
    let path = dir.join(LIBRARIES);
    let no = |e: String| {
        let at = path.display();
        format!("The record of what people brought to their apps ({at}) cannot be read, so nothing is touched: {e}. Bring that file back from a backup.")
    };
    match std::fs::read(&path) {
        Ok(text) => serde_json::from_slice(&text).map_err(|e| no(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Libraries::new()),
        Err(e) => Err(no(e.to_string())),
    }
}

/// `state` with what its second file says. One that cannot be read stops no
/// app: only what needs a copy. `keyed` is what the first says of it.
pub(super) fn beside(dir: &Path, mut state: State, keyed: &BTreeSet<String>) -> State {
    let path = dir.join("copies.json");
    match second(&path, keyed) {
        Ok(beside) => {
            state.unread = None;
            state.with(beside)
        }
        Err(e) => {
            state.unread = Some(format!(
                "The record of the copies ({}) cannot be read, so nothing is done that needs one: {e}. Bring that file back from a backup. Or delete it: the copies are then forgotten, and so is which version each app that is off had. Put such an app on again only in a version at least as new.",
                path.display()
            ));
            state
        }
    }
}

fn second(path: &Path, keyed: &BTreeSet<String>) -> Result<Beside, String> {
    let mut all = match std::fs::read(path) {
        Ok(text) => serde_json::from_slice(&text).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Beside::default()),
        Err(e) => return Err(e.to_string()),
    };
    kept::back(&mut all, keyed);
    serde_json::from_value(all).map_err(|e| e.to_string())
}

pub fn save(state: &State) -> Result<(), String> {
    save_at(&dir(), state)
}

pub(super) fn save_at(dir: &Path, state: &State) -> Result<(), String> {
    let (text, beside) = state.texts().map_err(|e| e.to_string())?;
    let beside_at = dir.join("copies.json");
    std::fs::create_dir_all(dir)
        // First: no folder is known here before it is known what it is.
        .and_then(|()| save_libraries(dir, &state.libraries))
        .and_then(|()| match &beside {
            _ if state.unread.is_some() => Ok(()),
            None if !beside_at.exists() => Ok(()),
            None => std::fs::remove_file(&beside_at).map(|()| flush(dir)),
            Some(beside) => write_atomic(&beside_at, beside, Access::Private),
        })
        .and_then(|()| write_atomic(&dir.join("state.json"), &text, Access::Private))
        .map_err(|e| e.to_string())
}

fn save_libraries(dir: &Path, all: &Libraries) -> std::io::Result<()> {
    if libraries_at(dir).as_ref() == Ok(all) {
        return Ok(());
    }
    let text = serde_json::to_vec_pretty(all)?;
    write_atomic(&dir.join(LIBRARIES), &text, Access::Private)
}

/// What was removed in `dir` stays so when the power goes.
fn flush(dir: &Path) {
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
}

/// Where the folders that are not in the Daedalus folder are.
pub fn places() -> Result<Places, String> {
    places_at(&dir())
}

pub fn places_at(dir: &Path) -> Result<Places, String> {
    match std::fs::read(dir.join("places.json")) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| {
            format!("the record of where folders are cannot be read, so nothing is touched: {e}")
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Places::default()),
        Err(e) => Err(format!("the record of where folders are: {e}")),
    }
}

pub fn save_places(places: &Places) -> Result<(), String> {
    save_places_at(&dir(), places)
}

pub(super) fn save_places_at(dir: &Path, places: &Places) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(places).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir)
        .and_then(|()| write_atomic(&dir.join("places.json"), &text, Access::Private))
        .map_err(|e| e.to_string())
}

pub(super) fn secret_file(dir: &Path, app: &str, name: &str) -> PathBuf {
    dir.join("secrets").join(app).join(format!("{name}.env"))
}

/// A secret's lines; None when it is not here. `app` and `name` are IDs of a
/// plan that was checked (render.rs `refusals`).
pub fn secret(app: &str, name: &str) -> Result<Option<String>, String> {
    match std::fs::read_to_string(secret_file(&dir(), app, name)) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("apps.{app}.secrets.{name}: {e}")),
    }
}

/// Keep a secret's lines, `NAME=value`.
pub fn put_secret(app: &str, name: &str, lines: &str) -> Result<(), String> {
    put_secret_at(&dir(), app, name, lines)
}

pub(super) fn put_secret_at(dir: &Path, app: &str, name: &str, lines: &str) -> Result<(), String> {
    let file = secret_file(dir, app, name);
    std::fs::create_dir_all(file.parent().unwrap_or(&file))
        .and_then(|()| write_atomic(&file, lines.as_bytes(), Access::Private))
        .map_err(|e| format!("apps.{app}.secrets.{name} was not kept: {e}"))?;
    // `write_atomic` flushed the app's folder; those above it may be new too.
    for above in file.ancestors().skip(2).take(3) {
        if let Ok(d) = std::fs::File::open(above) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

/// One value that was brought here for nothing.
pub fn drop_secret(app: &str, name: &str) {
    let _ = std::fs::remove_file(secret_file(&dir(), app, name));
}

/// Where a secret's value is, for the words that ask for it back.
pub fn secret_path(app: &str, name: &str) -> String {
    secret_file(&dir(), app, name).display().to_string()
}

/// When this machine made a secret, as its note says; None only when there is
/// no note. One that cannot be read is still a note.
pub fn made(app: &str, name: &str) -> Option<String> {
    made_at(&dir(), app, name)
}

pub(super) fn made_at(dir: &Path, app: &str, name: &str) -> Option<String> {
    match std::fs::read_to_string(secret_file(dir, app, name).with_extension("made")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        note => Some(note.unwrap_or_default().trim().into()),
    }
}

/// Note that a secret's value was made here, at the time its file has.
pub fn note_made(app: &str, name: &str) -> Result<(), String> {
    note_made_at(&dir(), app, name)
}

pub(super) fn note_made_at(dir: &Path, app: &str, name: &str) -> Result<(), String> {
    let file = secret_file(dir, app, name);
    let when = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .map_err(|e| e.to_string())?;
    let when = when.duration_since(SystemTime::UNIX_EPOCH);
    let when = crate::time::rfc3339_of(when.map_or(0, |d| d.as_secs()));
    let note = file.with_extension("made");
    write_atomic(&note, format!("{when}\n").as_bytes(), Access::Private).map_err(|e| e.to_string())
}

/// The apps that have secrets here.
pub fn with_secrets() -> Vec<String> {
    let all = std::fs::read_dir(dir().join("secrets"));
    let names = all.into_iter().flatten().flatten();
    names
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

/// All of an app's secrets and their notes gone. `app` was checked (goes.rs).
pub fn forget_secrets(app: &str) -> Result<(), String> {
    forget_secrets_at(&dir(), app)
}

pub(super) fn forget_secrets_at(dir: &Path, app: &str) -> Result<(), String> {
    let all = dir.join("secrets");
    match std::fs::remove_dir_all(all.join(app)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        gone => gone.map_err(|e| e.to_string())?,
    }
    // The last one's: what holds them goes too.
    flush(&all);
    let _ = std::fs::remove_dir(&all);
    flush(dir);
    Ok(())
}

/// Make a secret's value and keep it.
pub fn mint_secret(app: &str, name: &str, variable: &str) -> Result<(), String> {
    let value: String = (0..4).map(|_| mint_id()).collect();
    put_secret(app, name, &format!("{variable}={value}\n"))
}
