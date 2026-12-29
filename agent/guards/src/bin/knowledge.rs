//! The rules of src/knowledge.rs on a folder: this repository
//! (`./dev check knowledge`), or a home's own, beside its engine:
//!
//! ```text
//! knowledge <folder> --exceptions <file> --today <YYYY-MM-DD> [--engine <folder>] [--papers <folder>]...
//! ```
//!
//! No wait may begin after `--today`: the caller has the clock.
//! With `DAEDALUS_GUARDS_LOWER=1` it takes what is no longer needed out of the
//! exceptions; a rule that is not in the file yet starts with what there is.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use daedalus_guards::exceptions::{look, lowering};
use daedalus_guards::knowledge::{Tree, RULES};
use daedalus_guards::read::Repo;

fn main() -> ExitCode {
    let (mut folder, mut engine, mut exceptions) = (None, None, None);
    let (mut today, mut papers) = (None, Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage());
        match arg.as_str() {
            "--engine" => engine = Some(value()),
            "--exceptions" => exceptions = Some(PathBuf::from(value())),
            "--today" => today = Some(value()),
            "--papers" => papers.push(value().trim_end_matches('/').to_string() + "/"),
            _ if arg.starts_with('-') || folder.is_some() => usage(),
            _ => folder = Some(arg),
        }
    }
    let (Some(folder), Some(exceptions), Some(today)) = (folder, exceptions, today) else {
        usage()
    };
    let tree = Tree {
        repo: Repo::at(Path::new(&folder)),
        engine: engine.map(|e| Repo::at(Path::new(&e))),
        papers,
        today,
    };
    let mut good = true;
    for (rule, read, why) in RULES {
        let said = look(&exceptions, rule, &read(&tree));
        if !said.is_empty() {
            good = false;
            eprintln!("{why}\n{}\n", said.join("\n"));
        }
    }
    if !good {
        eprintln!(
            "What is fewer than {} has is good: lower the number there, or delete it at 0.",
            exceptions.display()
        );
        return ExitCode::FAILURE;
    }
    let done = if lowering() { "written" } else { "ok" };
    println!(
        "{done}: {} rules, {} files",
        RULES.len(),
        tree.repo.files.len()
    );
    ExitCode::SUCCESS
}

fn usage() -> ! {
    eprintln!("knowledge <folder> --exceptions <file> --today <YYYY-MM-DD> [--engine <folder>] [--papers <folder>]...");
    std::process::exit(2)
}
