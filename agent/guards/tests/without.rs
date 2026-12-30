//! Every app that is a folder of the contract taken out, each in its turn: no
//! link and no comment leads into it. What names it is `folders` in
//! tests/guards.rs; what the home makes of the others, agent/plan/tests/without.rs.

use daedalus_guards::exceptions::Files;
use daedalus_guards::folders::{apps, App};
use daedalus_guards::knowledge::{links, Tree};
use daedalus_guards::read::Repo;
use daedalus_guards::rules::gone;

fn dead(repo: Repo) -> Files {
    let mut dead = gone(&repo);
    let tree = Tree {
        repo,
        engine: None,
        papers: Vec::new(),
        today: String::new(),
    };
    dead.extend(links(&tree));
    dead
}

/// The lines that lead nowhere once this app is gone, and did not before.
fn left(app: &App, before: &Files) -> Vec<String> {
    let mut repo = Repo::open();
    repo.files.retain(|f| !f.starts_with(&app.dir));
    let mut left = Vec::new();
    for (file, now) in dead(repo) {
        let known = before.get(&file).map_or(&[][..], |f| &f.lines);
        let new = now.lines.iter().filter(|l| !known.contains(l));
        left.extend(new.map(|l| format!("{}: {file}:{l}", app.id)));
    }
    left
}

#[test]
fn nothing_leads_into_a_folder() {
    let before = &dead(Repo::open());
    let apps = apps(&Repo::open());
    let folders: Vec<_> = apps.iter().filter(|app| app.folder).collect();
    // Each reads the whole repository: some at a time, however many there are.
    let left: Vec<String> = std::thread::scope(|s| {
        let some = folders.chunks(folders.len().div_ceil(8).max(1));
        let some: Vec<_> = some
            .map(|some| s.spawn(move || some.iter().flat_map(|app| left(app, before)).collect()))
            .collect();
        let each = some.into_iter().map(|t| t.join().unwrap());
        each.collect::<Vec<Vec<_>>>().concat()
    });
    assert!(
        left.is_empty(),
        "It leads into an app's folder:\n{}",
        left.join("\n")
    );
}
