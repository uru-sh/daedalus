//! `daedalus-plan < input.json`: the plan, or why there is none, as one JSON
//! object on stdout: `{"plan": …}` or `{"refused": ["…"]}`. A refusal is an
//! answer, so it exits 0.
//!
//! `daedalus-plan index <platform> <told> <ours> [<their own>…]`: every app's folder under these,
//! whole or with the sentences that say why not (agent/folders), and the
//! manifest the resolver takes for each, with what a home that evaluates needs
//! to say the rest: `images` of its versions.json for that platform, `unmet` by
//! role and `noVersion`, and `gone` for an app without a folder.
use daedalus_folders::home::{gone, meets};
use daedalus_folders::{home_of, From, Root};
use daedalus_plan::folder;
use daedalus_plan::resolve::{resolve, Input};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{stdin, stdout, Write};
use std::path::Path;

fn main() -> std::io::Result<()> {
    let mut words = std::env::args().skip(1);
    let answer = match words.next().as_deref() {
        Some("index") => index(&words.collect::<Vec<_>>()),
        _ => plan(),
    };
    writeln!(stdout(), "{answer}")
}

fn plan() -> Value {
    let answer = serde_json::from_reader::<_, Input>(stdin().lock())
        .map_err(|e| vec![format!("the site's choices cannot be read: {e}")])
        .and_then(|input| resolve(&input));
    match answer {
        Ok(plan) => json!({ "plan": plan }),
        Err(why) => json!({ "refused": why }),
    }
}

/// What the reader cannot see in the folders.
#[derive(Deserialize)]
struct Told {
    /// The apps that are no folder, by ID.
    others: BTreeMap<String, Value>,
    /// Whose an app is, as the home wrote it down.
    from: BTreeMap<String, From>,
}

fn index(words: &[String]) -> Value {
    let [platform, told, ours, own @ ..] = words else {
        panic!("a platform, what the home told, ours, then its own folders");
    };
    let told = std::fs::read(told).expect("what the home told");
    let told: Told = serde_json::from_slice(&told).expect("what the home told");
    let own = own.iter().map(|at| Root::on_disk(From::Own, Path::new(at)));
    let mut index = home_of(
        Root::others(&told.others),
        Root::on_disk(From::Daedalus, Path::new(ours)),
        own.collect(),
        &told.from,
    );
    let manifests = folder::manifests(&mut index);
    let mut answer = json!(index);
    for (id, manifest) in manifests {
        let entry = &index.apps[&id];
        let app = &mut answer["apps"][&id];
        app["manifest"] = manifest;
        app["images"] = json!(folder::images(entry, platform));
        app["unmet"] = json!(folder::unmet(&index, entry));
        app["noVersion"] = entry.no_version().into();
    }
    answer["gone"] = gone("{name}").into();
    answer["meets"] = meets().into();
    answer
}
