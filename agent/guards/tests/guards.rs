//! One test for each rule of src/rules.rs.

use daedalus_guards::exceptions::{check, risen};
use daedalus_guards::folders;
use daedalus_guards::read::Repo;
use daedalus_guards::rules;

macro_rules! guard {
    ($name:ident, $why:literal) => {
        #[test]
        fn $name() {
            check(stringify!($name), $why, &rules::$name(&Repo::open()));
        }
    };
}

guard!(gone, "A comment names a file that is not there.");
guard!(
    sleeps,
    "Wait with `Shutdown::wait` (agent/src/util.rs), which a stop ends."
);
guard!(
    programs,
    "Run a program through agent/src/exec.rs, which has a time limit."
);
guard!(
    waits,
    "agent/src/exec.rs waits for a program, with a time limit."
);
guard!(
    clocks,
    "The time is asked in agent/src/time.rs, and in agent/core/src/time.rs."
);
guard!(systems, "Which system this is, is asked in agent/src/os/.");
guard!(
    arrows,
    "An area names one above it: core, os, node, controller, service/web."
);
guard!(long_rust, "A Rust file has 800 lines at most: split it.");
guard!(
    long_screens,
    "A page's file has 400 lines at most: split it, one file per board."
);
guard!(
    unrun,
    "`#[ignore = \"run by agent/<script>.sh\"]`, and a workflow runs the script."
);

guard!(
    code_folders,
    "Code is the way out of the apps that come with Daedalus for what data cannot say, and their \
     number only falls. Say it in app.json or page.json."
);

#[test]
fn no_rule_has_more_exceptions_than_before() {
    let risen = risen();
    assert!(risen.is_empty(), "{}", risen.join("\n"));
}

/// `cargo test -p daedalus-guards folders -- --nocapture` prints the table.
#[test]
fn folders() {
    let repo = Repo::open();
    let found = folders::folders(&repo);
    println!("{}", folders::table(&repo, &found));
    check(
        "folders",
        "An app is one folder, nix/modules/<id>/, and nothing outside names it. Move what \
         names it into the folder, or read it from its module.json.",
        &found,
    );
}
