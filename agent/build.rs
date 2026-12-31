//! Two things at build time. The version the binary reports: the crate's,
//! and for a build that is not a release — the box's, which nix names by the
//! hash of the source it builds — `+<id>` after it (`DAEDALUS_BUILD_ID`), so
//! two different binaries never report the same version (agent/README.md
//! "Versions"). And on Windows, the daedalus icon and the version block in
//! both executables, so Explorer, Task Manager and the file's Properties
//! dialog show what they are. With the `controller` feature, the home's pages
//! too (`pages`), and the folders of the apps it comes with (`folders`). And the
//! integrations, found in those folders (found.rs).

#[path = "found.rs"]
mod found;

use std::io::Write;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=DAEDALUS_BUILD_ID");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let id = std::env::var("DAEDALUS_BUILD_ID")
        .unwrap_or_default()
        .trim()
        .to_string();
    // Semver build metadata: dot-separated, non-empty identifiers of
    // letters, digits and '-'.
    let valid = id.split('.').all(|part| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    let version = if id.is_empty() {
        version
    } else if valid {
        format!("{version}+{id}")
    } else {
        panic!("DAEDALUS_BUILD_ID is {id:?}: dot-separated letters, digits and '-' only");
    };
    println!("cargo:rustc-env=DAEDALUS_VERSION={version}");

    found::write(
        "../nix/modules",
        "mod.rs",
        "pub const ALL: &[&Integration]",
        "&{}::INTEGRATION",
        "#[cfg(test)] &sample::INTEGRATION",
    );

    if std::env::var_os("CARGO_FEATURE_CONTROLLER").is_some() {
        pages().expect("the pages of a home");
        folders().expect("the folders of the apps");
    }

    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        // The new look's (../look/native.xcconfig), as app/build.rs chooses it.
        let switch = "../look/native.xcconfig";
        println!("cargo:rerun-if-changed={switch}");
        println!("cargo:rerun-if-env-changed=LOOK");
        let new = std::env::var("LOOK").map_or_else(
            |_| std::fs::read_to_string(switch).is_ok_and(|s| s.lines().any(|l| l == "LOOK = NEW")),
            |v| v == "NEW",
        );
        res.set_icon(if new {
            "assets/new/icon.ico"
        } else {
            "assets/icon.ico"
        });
        res.set("ProductName", "Daedalus Agent");
        res.set("FileDescription", "Daedalus Agent");
        res.set("CompanyName", "daedalus");
        res.set("LegalCopyright", "MIT");
        if let Err(e) = res.compile() {
            println!("cargo:warning=resource not embedded: {e}");
        }
    }
}

/// The built pages (controller-web/build.mjs) in the directory
/// `DAEDALUS_PAGES` names, as one compressed file the binary carries: what a
/// computer without nix shows when it keeps its home itself
/// (src/controller/home/pages.rs reads it). Without the variable it is empty,
/// and no home starts there.
fn pages() -> std::io::Result<()> {
    println!("cargo:rerun-if-env-changed=DAEDALUS_PAGES");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("pages.bin");
    let Some(dir) = std::env::var_os("DAEDALUS_PAGES").filter(|d| !d.is_empty()) else {
        return std::fs::write(out, []);
    };
    let dir = PathBuf::from(dir);
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files = Vec::new();
    list(&dir, &dir, &mut files)?;
    files.sort();
    assert!(
        files.iter().any(|(name, _)| name == "index.html"),
        "DAEDALUS_PAGES has no index.html"
    );
    let read = |(name, path): (String, PathBuf)| Ok((name, std::fs::read(path)?));
    pack(&out, files.into_iter().map(read))
}

/// Every app's folder (nix/modules/*/ with an app.json, or a group of them),
/// which the home reads as it starts (src/controller/folders.rs). Of `code/` the
/// names and code.json, and of a folder that the reader before this one still reads, that
/// it is there (17.10).
fn folders() -> std::io::Result<()> {
    let root = Path::new("../nix/modules");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    for entry in std::fs::read_dir(root)? {
        let dir = entry?.path();
        let (new, old) = (["app.json", "group.json"], dir.join("module.json"));
        if new.iter().any(|f| dir.join(f).exists()) {
            list(root, &dir, &mut files)?;
        } else if old.exists() {
            list_one(root, old, &mut files);
        }
    }
    // What we know of an app is for whoever works on it, never in the program.
    files.retain(|(name, _)| !name.contains("/.") && !name.ends_with("/AGENTS.md"));
    files.sort();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("folders.bin");
    let read = |(name, path): (String, PathBuf)| {
        let code = name.contains("/code/") && !name.ends_with("/code/code.json");
        let named = code || name.ends_with("/module.json");
        let bytes = if named {
            Vec::new()
        } else {
            std::fs::read(path)?
        };
        Ok((name, bytes))
    };
    pack(&out, files.into_iter().map(read))
}

/// `name length bytes` for each file, compressed.
fn pack(
    out: &Path,
    files: impl Iterator<Item = std::io::Result<(String, Vec<u8>)>>,
) -> std::io::Result<()> {
    let mut packed =
        flate2::GzBuilder::new().write(std::fs::File::create(out)?, flate2::Compression::best());
    for file in files {
        let (name, bytes) = file?;
        for part in [name.as_bytes(), &bytes] {
            packed.write_all(&(part.len() as u32).to_le_bytes())?;
            packed.write_all(part)?;
        }
    }
    packed.finish()?.sync_all()
}

fn list(root: &Path, dir: &Path, files: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            list(root, &path, files)?;
        } else {
            list_one(root, path, files);
        }
    }
    Ok(())
}

fn list_one(root: &Path, path: PathBuf, files: &mut Vec<(String, PathBuf)>) {
    let name = path.strip_prefix(root).expect("under the root");
    let name = name.to_str().expect("a plain name").replace('\\', "/");
    files.push((name, path));
}
