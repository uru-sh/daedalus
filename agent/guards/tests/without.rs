//! Every app that is a folder of the contract taken out, each in its turn: no
//! link and no comment leads into it. What names it is `folders` in
//! tests/guards.rs; what the home makes of the others, agent/plan/tests/without.rs.

use daedalus_guards::exceptions::Files;
use daedalus_guards::folders::apps;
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

#[test]
fn nothing_leads_into_a_folder() {
    let before = &dead(Repo::open());
    let apps = apps(&Repo::open());
    let said: Vec<String> = std::thread::scope(|s| {
        let each = apps.iter().filter(|app| app.folder);
        let each: Vec<_> = each
            .map(|app| {
                s.spawn(move || {
                    let mut repo = Repo::open();
                    repo.files.retain(|f| !f.starts_with(&app.dir));
                    let all = dead(repo).into_iter().flat_map(|(file, now)| {
                        let known = before.get(&file).map_or(&[][..], |f| &f.lines);
                        let new = now.lines.into_iter().filter(|l| !known.contains(l));
                        new.map(|l| format!("{}: {file}:{l}", app.id))
                            .collect::<Vec<_>>()
                    });
                    all.collect::<Vec<_>>()
                })
            })
            .collect();
        each.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(
        said.is_empty(),
        "A link into an app's folder:\n{}",
        said.join("\n")
    );
}
