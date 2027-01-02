//! The pages are the browser's build (controller-web/build.mjs), put in the
//! executable. A debug build without them carries one line saying so, for
//! clippy and the tests; a release without them fails.
use std::path::PathBuf;

const COMMANDS: &[&str] = &[
    "bootstrap",
    "act",
    "computer",
    "ask_computer",
    "join",
    "code",
    "removal",
    "report",
    "inventory",
];

/// The new look's icons are another set of files: `LOOK = NEW` in the one
/// switch, or LOOK=NEW in the environment to try it.
fn new_look() -> bool {
    const SWITCH: &str = "../../look/native.xcconfig";
    println!("cargo:rerun-if-changed={SWITCH}");
    println!("cargo:rerun-if-env-changed=LOOK");
    println!("cargo:rustc-check-cfg=cfg(look_new)");
    std::env::var("LOOK").map_or_else(
        |_| std::fs::read_to_string(SWITCH).is_ok_and(|s| s.lines().any(|l| l == "LOOK = NEW")),
        |v| v == "NEW",
    )
}

fn main() {
    let mut config = serde_json::json!({});
    let new = new_look();
    if new {
        println!("cargo:rustc-cfg=look_new");
        config["bundle"] =
            serde_json::json!({"icon": ["../assets/new/icon.png", "../assets/new/icon.ico"]});
    }
    let pages = PathBuf::from("../../ui/dist/controller");
    println!("cargo:rerun-if-changed={}", pages.display());
    if !pages.join("index.html").is_file() {
        assert!(
            std::env::var("PROFILE").as_deref() != Ok("release"),
            "no pages in ui/dist/controller: run node controller-web/build.mjs"
        );
        let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it")).join("pages");
        std::fs::create_dir_all(&out).expect("the build directory is writable");
        std::fs::write(
            out.join("index.html"),
            "<!doctype html><title>Daedalus</title><p>Built without its pages.</p>",
        )
        .expect("the build directory is writable");
        config["build"] = serde_json::json!({"frontendDist": out});
    }
    if config != serde_json::json!({}) {
        println!("cargo:rustc-env=TAURI_CONFIG={config}");
        std::env::set_var("TAURI_CONFIG", config.to_string());
    }
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS))
            .windows_attributes(
                tauri_build::WindowsAttributes::new().window_icon_path(if new {
                    "../assets/new/icon.ico"
                } else {
                    "../assets/icon.ico"
                }),
            ),
    )
    .expect("the app's configuration");
}
