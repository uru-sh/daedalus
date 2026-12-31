use super::*;
use crate::core::allow::{Allow, Offer};
use crate::core::config::UpdateMode;

/// What 0.51 wrote for a Mac that joined a home and gave it four things.
const JOINED: &str = "\
# by hand
settings_address = \"box.lan:7788\"
settings_key = \"3f2a:9c01\"
updates = \"self\"
allow = [\"state\", \"claude_sessions\", \"runners\", \"providers\"]
allow_version = 2
";
/// And for one that keeps a home of its own.
const HOME: &str = "\
updates = \"self\"
holds = [\"settings\", \"sign-in\", \"database\", \"door\", \"builds\"]
allow = [\"state\", \"remote_control\"]
allow_version = 2
";

/// What is kept for them does not stay by being forgotten.
#[test]
fn nothing_of_before_is_left_when_its_day_comes() {
    let now = semver::Version::parse(crate::VERSION).unwrap();
    assert!(
        (now.major, now.minor) < before::GOES_IN,
        "take out what core/src/link/before.rs lists, or move GOES_IN"
    );
}

fn at(name: &str, config: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("daedalus-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    std::fs::write(&path, config).unwrap();
    path
}

fn read(path: &Path) -> Config {
    crate::core::config::load_at(path).unwrap()
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn offers(cfg: &Config) -> Vec<Offer> {
    Allow::of(cfg.allow.as_deref()).entries().unwrap()
}

#[test]
fn a_joined_computer_keeps_its_home_and_what_it_allowed() {
    let path = at("moved-joined", JOINED);
    files(&path).unwrap();
    let cfg = read(&path);
    assert_eq!(cfg.settings_address.as_deref(), Some("box.lan:7788"));
    assert_eq!(cfg.settings_key.as_deref(), Some("3f2a:9c01"));
    assert!(cfg.duties.is_empty());
    let want = [
        Offer::State,
        Offer::ClaudeSessions,
        Offer::Builds,
        Offer::Models,
    ];
    let mut got = offers(&cfg);
    got.sort_by_key(|o| want.iter().position(|w| w == o));
    assert_eq!(got, want);
    let now = text(&path);
    assert!(now.starts_with("# by hand\n"), "{now}");
    assert!(now.contains("allow_version = 3"));
    // One more start changes nothing.
    files(&path).unwrap();
    assert_eq!(text(&path), now);
}

#[test]
fn a_home_keeps_its_two_duties() {
    let path = at("moved-home", HOME);
    files(&path).unwrap();
    let cfg = read(&path);
    assert_eq!(cfg.duties, Duty::ALL);
    assert_eq!(cfg.updates, UpdateMode::SelfInstall);
    assert_eq!(offers(&cfg), [Offer::State, Offer::RemoteControl]);
    assert!(!text(&path).contains("holds"));
}

#[test]
fn the_words_of_before_0_48_are_moved_too() {
    let was = "mode = \"node\"\ncontroller_address = \"box:1\"\ncontroller_pin = \"3f2a:9c01\"\n\
               allow = [\"runners\"]\n";
    let path = at("moved-047", was);
    files(&path).unwrap();
    let cfg = read(&path);
    assert_eq!(cfg.settings_address.as_deref(), Some("box:1"));
    assert_eq!(cfg.settings_key.as_deref(), Some("3f2a:9c01"));
    assert_eq!(offers(&cfg), [Offer::Builds]);
    // What a list without a number leaves out is still to be settled.
    assert_eq!(cfg.allow_version, 0);

    let path = at("moved-047-home", "mode = \"controller\"\n");
    files(&path).unwrap();
    let cfg = read(&path);
    assert_eq!(
        (&cfg.duties[..], cfg.updates),
        (&Duty::ALL[..], UpdateMode::Nix)
    );
}

/// Before the first start too: left in the file, the home of before would come
/// back at that start.
#[test]
fn an_install_over_an_older_file_joins_the_new_home() {
    let path = at("moved-install", "controller_pin = \"3f2a:9c01\"\n");
    let new = Config {
        settings_key: Some("77aa:0b1c".into()),
        ..Config::default()
    };
    crate::core::config::write_link_config_at(&path, &new).unwrap();
    files(&path).unwrap();
    assert_eq!(read(&path).settings_key, new.settings_key);
}

#[test]
fn a_file_of_today_or_none_is_left_alone() {
    for config in [
        "",
        "duties = [ \"settings\", \"sign-in\" ]\nupdates = \"nix\"\n",
        "allow = [\"builds\"]\nallow_version = 3\n",
    ] {
        let path = at("moved-today", config);
        files(&path).unwrap();
        assert_eq!(text(&path), config);
    }
    let path = at("moved-none", "");
    std::fs::remove_file(&path).unwrap();
    files(&path).unwrap();
    assert!(!path.exists());
}

/// One file is written and one goes, so a cut falls between them or before both.
#[test]
fn a_cut_is_finished_at_the_next_start() {
    let start = |name| {
        let path = at(name, JOINED);
        std::fs::write(path.with_file_name("jobs.json"), "[]").unwrap();
        path
    };
    let uncut = start("moved-uncut");
    files(&uncut).unwrap();
    assert!(!uncut.with_file_name("jobs.json").exists());

    let cut = start("moved-cut");
    config(&cut).unwrap();
    assert!(cut.with_file_name("jobs.json").exists());
    files(&cut).unwrap();
    assert!(!cut.with_file_name("jobs.json").exists());
    assert_eq!(text(&cut), text(&uncut));
}

/// The other way it can be cut: the new agent does not last and the old one is
/// put back, which must find its own words; and then the update comes again.
#[test]
fn an_update_that_goes_back_leaves_the_old_words() {
    for was in [JOINED, HOME] {
        let path = at("moved-back", was);
        files(&path).unwrap();
        back(&path, path.parent().unwrap()).unwrap();
        let there: toml::Table = text(&path).parse().unwrap();
        let old: toml::Table = was.parse().unwrap();
        assert_eq!(there, old);
        // Cut before the old agent was in place: the rollback runs again.
        back(&path, path.parent().unwrap()).unwrap();
        assert_eq!(text(&path).parse::<toml::Table>().unwrap(), old);
        files(&path).unwrap();
        assert_eq!(read(&path).allow_version, ALLOW_VERSION);
        assert_eq!(read(&path).duties.is_empty(), was == JOINED);
    }
}

#[test]
fn a_file_that_would_not_read_is_kept() {
    for config in ["allow = [\n", "allow_version = 2\nupdates = \"weekly\"\n"] {
        let path = at("moved-broken", config);
        let _ = files(&path);
        assert_eq!(text(&path), config);
    }
}

/// The runner of 0.51 finds its own plans when its update is taken back, and
/// ours reads them when the update comes again.
#[test]
fn the_plans_on_the_disk_go_back_with_the_config() {
    let path = at("moved-plans", JOINED);
    let dir = path.parent().unwrap();
    let file = dir.join("containers/state.json");
    std::fs::create_dir_all(dir.join("containers")).unwrap();
    let doc = include_str!("../../../../nix/tests/plan.json");
    let doc: serde_json::Value = serde_json::from_str(doc).unwrap();
    let state = serde_json::json!({ "current": doc });
    std::fs::write(&file, state.to_string()).unwrap();
    std::fs::write(dir.join("placed.json"), "{").unwrap();
    files(&path).unwrap();
    back(&path, dir).unwrap();
    let there: serde_json::Value = serde_json::from_str(&text(&file)).unwrap();
    assert_eq!(there["current"]["version"], 3);
    let homes = there["current"]["homes"].as_object().unwrap();
    assert!(homes.keys().all(|thing| !thing.contains('#')));
    let ours: crate::node::containers::State = serde_json::from_value(there).unwrap();
    assert_eq!(serde_json::to_value(ours.current.unwrap()).unwrap(), doc);
    assert_eq!(text(&dir.join("placed.json")), "{");
}
