//! Daedalus Agent.app: the one form the Mac's agent ships in, and where it
//! runs from.
//!
//! ```text
//! /Library/Application Support/daedalus-agent/Daedalus Agent.app   what launchd runs, root's
//! /Library/Application Support/daedalus-agent/.update/             the slot's work (update/slot.rs), root 0700
//! /Applications/Daedalus Agent.app                                 what the user dragged: an opener
//! ```
//!
//! The canonical bundle sits in a folder chain only root can write
//! (review B1): a root daemon that ran from `/Applications`, which every
//! admin can rename entries in, could be swapped for another bundle without
//! a password. The copy in `/Applications` is the user's own; opening it
//! starts the menu bar app, or installs (app/src/os/macos.rs).
//!
//! Installing and updating are one path (review S2): the bundle is copied
//! (`install`) or unpacked (the updater) into the slot's stage, where only
//! root can reach it; sealed there — root's, closed to writers, no
//! quarantine — and checked; and only then exchanged with the live one.
//! Nothing is ever chowned where a user could still change it. The check
//! (`check`) is what the bundle says it is and that its service answers
//! with that version before anything is swapped (review S4e); the updater
//! alone also asks for Apple's signature with this team's ID and the fixed
//! identifiers (S1): `install`'s trust is the administrator password that
//! ran it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::called::{mine, Called, BOTH, NEW, OLD};
use crate::node::update::Slot;

/// The Developer ID team that signs every release.
pub const TEAM_ID: &str = daedalus_names::APPLE_TEAM;
pub fn app_name(c: &Called) -> String {
    format!("{}.app", c.app)
}

/// Where a user drags the app from the disk image.
pub fn applications_copy(c: &Called) -> PathBuf {
    Path::new("/Applications").join(app_name(c))
}

/// The folder the canonical bundle lives in, fixed: `data_dir` and
/// `DAEDALUS_AGENT_DATA_DIR` move state, never what launchd runs.
pub fn home() -> PathBuf {
    super::home_of(mine())
}

pub fn canonical() -> PathBuf {
    canonical_of(mine())
}

pub fn canonical_of(c: &Called) -> PathBuf {
    super::home_of(c).join(app_name(c))
}

pub fn slot() -> Slot {
    slot_of(mine())
}

pub fn slot_of(c: &Called) -> Slot {
    Slot {
        live: canonical_of(c),
        work: super::home_of(c).join(".update"),
    }
}

/// Whose names the programs in a bundle have: the bundle's own.
fn called(app: &Path) -> &'static Called {
    let new = app.file_name() == Some(OsStr::new(&app_name(&NEW)));
    BOTH[usize::from(new)]
}

pub fn service_exe(app: &Path) -> PathBuf {
    app.join("Contents/MacOS").join(called(app).service)
}

pub fn tray_exe(app: &Path) -> PathBuf {
    app.join("Contents/MacOS").join(called(app).window)
}

/// The bundle this executable runs from, links resolved; None outside one
/// (a development build).
pub fn running_app() -> Option<PathBuf> {
    let exe = std::fs::canonicalize(std::env::current_exe().ok()?).ok()?;
    app_of(&exe)
}

/// `<X>.app` of `<X>.app/Contents/MacOS/<exe>`.
fn app_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe
        .parent()
        .filter(|p| p.file_name() == Some(OsStr::new("MacOS")))?;
    let contents = macos
        .parent()
        .filter(|p| p.file_name() == Some(OsStr::new("Contents")))?;
    let app = contents
        .parent()
        .filter(|p| p.extension() == Some(OsStr::new("app")))?;
    Some(app.to_path_buf())
}

/// What a bundle's Info.plist says it is.
#[derive(Debug, PartialEq)]
pub struct Info {
    pub id: String,
    pub version: semver::Version,
}

pub fn info(app: &Path) -> Result<Info> {
    let path = app.join("Contents/Info.plist");
    let value =
        plist::Value::from_file(&path).with_context(|| format!("reading {}", path.display()))?;
    let dict = value
        .as_dictionary()
        .with_context(|| format!("{} is not a dictionary", path.display()))?;
    let text = |key: &str| {
        dict.get(key)
            .and_then(plist::Value::as_string)
            .with_context(|| format!("{} has no {key}", path.display()))
    };
    let version = text("CFBundleShortVersionString")?;
    Ok(Info {
        id: text("CFBundleIdentifier")?.to_string(),
        version: semver::Version::parse(version)
            .with_context(|| format!("{} version {version:?}", path.display()))?,
    })
}

/// The installed bundle's version, when both jobs point at it; None when
/// the agent is not installed as an app.
pub fn installed() -> Option<semver::Version> {
    if !super::launchd::daemon_plist().exists() {
        return None;
    }
    info(&canonical()).ok().map(|i| i.version)
}

/// Apple's designated requirement for one of our executables: a Developer
/// ID certificate of our team, and the identifier it was signed with.
pub fn requirement(identifier: &str) -> String {
    format!(
        "anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
         and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
         and certificate leaf[subject.OU] = \"{TEAM_ID}\" and identifier \"{identifier}\""
    )
}

/// One of Apple's tools, by its absolute path, with a deadline (exec.rs): a
/// copy, an unpack or a signature check of the bundle, which take seconds.
fn run(program: &str, args: &[&OsStr]) -> Result<()> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    crate::exec::stdout_or(
        cmd,
        std::time::Duration::from_secs(300),
        crate::exec::Text::Lossy,
    )
    .map(drop)
    .map_err(|e| {
        anyhow::anyhow!(
            "{program} {}: {e}",
            args.iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ")
        )
    })
}

/// A copy of the bundle at `src` in the slot's stage (`ditto` keeps the
/// signature, its extended attributes and the modes). Returns where.
pub fn stage_copy(src: &Path, slot: &Slot) -> Result<PathBuf> {
    slot.open_work()?;
    let dst = slot.fresh_stage()?;
    run("/usr/bin/ditto", &[src.as_os_str(), dst.as_os_str()])
        .with_context(|| format!("copying {}", src.display()))?;
    Ok(dst)
}

/// Whether the copy in /Applications should be replaced by the running
/// bundle: it is ours, and older.
fn dragged_is_stale(dragged: &Info, running: &Info) -> bool {
    dragged.id == running.id && running.id == mine().mac_app && dragged.version < running.version
}

/// The copy in /Applications brought up to the running bundle's version.
/// The updater replaces only the canonical bundle, so the copy a user
/// dragged (or Homebrew put) there stays at the version first installed,
/// and Spotlight and Finder open that one: an opener too old to ask the
/// menu bar app for its dashboard. Run by the menu bar app, as its user,
/// never by root: /Applications is the user's to write, not the daemon's.
/// A link or anything that is not our bundle is left alone. Returns
/// whether it replaced the copy.
pub fn refresh_dragged(running: &Path) -> Result<bool> {
    // The one of the old name goes when this has the new one.
    let was = applications_copy(&OLD);
    let to = applications_copy(mine());
    let dragged = match to.exists() {
        true => to.as_path(),
        false => was.as_path(),
    };
    let Ok(meta) = std::fs::symlink_metadata(dragged) else {
        return Ok(false);
    };
    if !meta.is_dir() {
        return Ok(false);
    }
    let (Ok(old), new) = (info(dragged), info(running)?) else {
        return Ok(false);
    };
    let other = dragged != to && old.id == OLD.mac_app;
    if !other && !dragged_is_stale(&old, &new) {
        return Ok(false);
    }
    let parent = dragged.parent().context("/Applications")?;
    let pid = std::process::id();
    let name = app_name(called(&to));
    let fresh = parent.join(format!(".{name}.new-{pid}"));
    let aside = parent.join(format!(".{name}.old-{pid}"));
    for p in [&fresh, &aside] {
        if std::fs::symlink_metadata(p).is_ok() {
            std::fs::remove_dir_all(p).with_context(|| format!("removing {}", p.display()))?;
        }
    }
    run("/usr/bin/ditto", &[running.as_os_str(), fresh.as_os_str()])
        .with_context(|| format!("copying {}", running.display()))?;
    if let Err(e) = std::fs::rename(dragged, &aside) {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(e).with_context(|| format!("moving {} aside", dragged.display()));
    }
    if let Err(e) = std::fs::rename(&fresh, &to) {
        let _ = std::fs::rename(&aside, dragged);
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(e).with_context(|| format!("placing {}", to.display()));
    }
    let _ = std::fs::remove_dir_all(&aside);
    Ok(true)
}

/// The downloaded archive unpacked into the slot's stage: it must hold the
/// slot's app and nothing else. Returns where.
pub fn stage_archive(zip: &Path, slot: &Slot) -> Result<PathBuf> {
    let dst = slot.fresh_stage()?;
    let stage = dst.parent().context("the stage has a directory")?;
    run(
        "/usr/bin/ditto",
        &[
            OsStr::new("-x"),
            OsStr::new("-k"),
            zip.as_os_str(),
            stage.as_os_str(),
        ],
    )
    .context("unpacking the bundle")?;
    let names: Vec<_> = std::fs::read_dir(stage)?
        .flatten()
        .map(|e| e.file_name())
        .collect();
    if names != [dst.file_name().unwrap_or_default()] {
        bail!("the archive holds {names:?}, not {} alone", dst.display());
    }
    Ok(dst)
}

/// No link anywhere in the bundle: root runs it, and a link could name a
/// file its user can still write.
fn no_links(dir: &Path) -> Result<()> {
    for e in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let e = e?;
        let kind = e.file_type()?;
        if kind.is_symlink() {
            bail!("{} is a link", e.path().display());
        }
        if kind.is_dir() {
            no_links(&e.path())?;
        }
    }
    Ok(())
}

/// The staged bundle made root's: no links, owned by root:wheel, nothing
/// writable by group or others, no quarantine. Only ever on a bundle in
/// the slot's stage, which no one else can reach.
pub fn seal(app: &Path) -> Result<()> {
    no_links(app)?;
    // Absent is not an error: a copy that never had it, or the updater's.
    let _ = run(
        "/usr/bin/xattr",
        &[
            OsStr::new("-r"),
            OsStr::new("-d"),
            OsStr::new("com.apple.quarantine"),
            app.as_os_str(),
        ],
    );
    run(
        "/usr/sbin/chown",
        &[OsStr::new("-R"), OsStr::new("root:wheel"), app.as_os_str()],
    )?;
    run(
        "/bin/chmod",
        &[OsStr::new("-R"), OsStr::new("go-w"), app.as_os_str()],
    )
}

/// Whether a staged bundle is the one to put in place: our identifier and
/// `want` in its Info.plist, both executables there, the service answering
/// `version` with `want` — run before anything is swapped, so a bundle that
/// dies at launch never replaces one that runs — and, when `signed`, Apple's
/// signature whole and our team's, with the fixed identifiers.
pub fn check(app: &Path, want: &semver::Version, signed: bool) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let c = called(app);
    let i = info(app)?;
    if i.id != c.mac_app {
        bail!("the bundle is {}, not {}", i.id, c.mac_app);
    }
    if i.version != *want {
        bail!("the bundle says {}, not {want}", i.version);
    }
    for exe in [service_exe(app), tray_exe(app)] {
        let m = std::fs::symlink_metadata(&exe)
            .with_context(|| format!("no {} in the bundle", exe.display()))?;
        if !m.is_file() || m.permissions().mode() & 0o111 == 0 {
            bail!("{} is not an executable file", exe.display());
        }
    }
    if signed {
        run(
            "/usr/bin/codesign",
            &[
                OsStr::new("--verify"),
                OsStr::new("--deep"),
                OsStr::new("--strict"),
                app.as_os_str(),
            ],
        )
        .context("the bundle's signature")?;
        for (path, id) in [
            (app.to_path_buf(), c.mac_app),
            (service_exe(app), c.mac_service),
        ] {
            let req = format!("={}", requirement(id));
            run(
                "/usr/bin/codesign",
                &[
                    OsStr::new("--verify"),
                    OsStr::new("--strict"),
                    OsStr::new("-R"),
                    OsStr::new(&req),
                    path.as_os_str(),
                ],
            )
            .with_context(|| {
                format!("{} is not signed by team {TEAM_ID} as {id}", path.display())
            })?;
        }
    }
    let said = crate::node::update::version_of(&service_exe(app))?;
    if said != *want {
        bail!("the bundle's service says {said}, not {want}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_older_copy_of_ours_is_replaced() {
        let at = |id: &str, v: &str| Info {
            id: id.to_string(),
            version: semver::Version::parse(v).unwrap(),
        };
        let running = at(OLD.mac_app, "0.38.2");
        assert!(dragged_is_stale(&at(OLD.mac_app, "0.34.0"), &running));
        assert!(!dragged_is_stale(&at(OLD.mac_app, "0.38.2"), &running));
        assert!(!dragged_is_stale(&at(OLD.mac_app, "0.39.0"), &running));
        assert!(!dragged_is_stale(
            &at("com.example.other", "0.1.0"),
            &running
        ));
    }

    #[test]
    fn the_running_bundle_is_found_from_its_executable() {
        let exe = Path::new("/Applications/Daedalus Agent.app/Contents/MacOS/daedalus-agent-tray");
        assert_eq!(
            app_of(exe),
            Some(PathBuf::from("/Applications/Daedalus Agent.app"))
        );
        for no in [
            "/usr/local/bin/daedalus-agent",
            "/x/Daedalus Agent.app/Contents/Resources/daedalus-agent",
            "/x/Daedalus Agent/Contents/MacOS/daedalus-agent",
        ] {
            assert_eq!(app_of(Path::new(no)), None, "{no}");
        }
        assert_eq!(
            canonical(),
            Path::new("/Library/Application Support/daedalus-agent/Daedalus Agent.app")
        );
    }

    #[test]
    fn the_requirement_names_our_team_and_the_identifier() {
        let r = requirement(OLD.mac_service);
        assert!(r.starts_with("anchor apple generic"));
        assert!(r.contains("leaf[subject.OU] = \"H8M3SN9RDZ\""));
        assert!(r.ends_with("identifier \"me.toscanini.daedalus-agent\""));
        // Developer ID: its intermediate and its leaf.
        assert!(r.contains("1.2.840.113635.100.6.2.6") && r.contains("1.2.840.113635.100.6.1.13"));
    }

    fn fake_app(root: &Path, id: &str, version: &str, says: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let app = root.join(app_name(&OLD));
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
                 <key>CFBundleIdentifier</key><string>{id}</string>\
                 <key>CFBundleShortVersionString</key><string>{version}</string>\
                 </dict></plist>"
            ),
        )
        .unwrap();
        for exe in [service_exe(&app), tray_exe(&app)] {
            std::fs::write(&exe, format!("#!/bin/sh\necho daedalus-agent {says}\n")).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        app
    }

    #[test]
    fn a_bundle_is_checked_for_its_identifier_its_version_and_its_answer() {
        let root = std::env::temp_dir().join(format!("daedalus-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let v = semver::Version::parse("0.24.0").unwrap();
        let app = fake_app(&root, OLD.mac_app, "0.24.0", "0.24.0");
        assert_eq!(
            info(&app).unwrap(),
            Info {
                id: OLD.mac_app.into(),
                version: v.clone()
            }
        );
        check(&app, &v, false).unwrap();
        // Another version than asked for, in the plist or from the binary.
        assert!(check(&app, &semver::Version::parse("0.24.1").unwrap(), false).is_err());
        let _ = std::fs::remove_dir_all(&root);
        let app = fake_app(&root, OLD.mac_app, "0.24.0", "0.23.1");
        assert!(check(&app, &v, false).is_err());
        // Another bundle altogether.
        let _ = std::fs::remove_dir_all(&root);
        let app = fake_app(&root, "com.example.other", "0.24.0", "0.24.0");
        assert!(check(&app, &v, false).is_err());
        // An executable that is a link: never sealed.
        let _ = std::fs::remove_dir_all(&root);
        let app = fake_app(&root, OLD.mac_app, "0.24.0", "0.24.0");
        std::fs::remove_file(tray_exe(&app)).unwrap();
        std::os::unix::fs::symlink("/tmp/anything", tray_exe(&app)).unwrap();
        assert!(no_links(&app).is_err());
        assert!(check(&app, &v, false).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
