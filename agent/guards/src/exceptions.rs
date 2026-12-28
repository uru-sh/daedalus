//! What still breaks a rule: exceptions.json.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::read::root;

/// What a rule found in one file.
#[derive(Default)]
pub struct Found {
    pub count: u64,
    /// `line: what`, for the person who added it.
    pub lines: Vec<String>,
}

impl Found {
    pub fn add(&mut self, line: usize, what: &str) {
        self.count += 1;
        self.lines.push(format!("{line}: {}", what.trim()));
    }
}

pub type Files = BTreeMap<String, Found>;
type List = BTreeMap<String, BTreeMap<String, u64>>;

fn file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("exceptions.json")
}

fn list(text: &str) -> List {
    serde_json::from_str(text).expect("exceptions.json: rule, file, how many")
}

/// Fails unless what was found is exactly what the list has.
pub fn check(rule: &str, why: &str, found: &Files) {
    let said = look(&file(), rule, found);
    let lower = "Fewer than agent/guards/exceptions.json has is good: write it down with \
                 DAEDALUS_GUARDS_LOWER=1 cargo test -p daedalus-guards";
    assert!(said.is_empty(), "\n{why}\n{}\n{lower}\n", said.join("\n"));
}

/// Whether the list is to be lowered, and nothing compared.
pub fn lowering() -> bool {
    std::env::var_os("DAEDALUS_GUARDS_LOWER").is_some()
}

/// Where what was found is not what the list in `file` has. Or lowers it.
pub fn look(file: &Path, rule: &str, found: &Files) -> Vec<String> {
    if lowering() {
        lower(file, rule, found);
        return Vec::new();
    }
    let all = list(&std::fs::read_to_string(file).expect("the exceptions"));
    let none = BTreeMap::new();
    compare(all.get(rule).unwrap_or(&none), found)
}

fn compare(known: &BTreeMap<String, u64>, found: &Files) -> Vec<String> {
    let (mut said, mut fewer) = (Vec::new(), Vec::new());
    for (file, f) in found {
        let may = known.get(file).copied().unwrap_or(0);
        if f.count > may {
            said.push(format!("{file}: {} where {may} may be", f.count));
            said.extend(f.lines.iter().map(|l| format!("  {file}:{l}")));
        }
    }
    for (file, may) in known {
        let now = found.get(file).map_or(0, |f| f.count);
        if now < *may {
            fewer.push(format!("{file}: {now} now, {may} in the list"));
        }
    }
    said.append(&mut fewer);
    said
}

/// The list, with what is no longer needed gone. No number is ever raised.
fn lower(file: &Path, rule: &str, found: &Files) {
    // One test at a time has the file.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = list(&std::fs::read_to_string(file).expect("the exceptions"));
    match all.get_mut(rule) {
        Some(known) => known.retain(|file, may| {
            *may = found.get(file).map_or(0, |f| f.count).min(*may);
            *may > 0
        }),
        // A new rule starts with what there is. It stays when it is empty.
        None => {
            let today = found.iter().map(|(file, f)| (file.clone(), f.count));
            all.insert(rule.into(), today.collect());
        }
    }
    let text = serde_json::to_string_pretty(&all).expect("a list");
    std::fs::write(file, text + "\n").expect("the exceptions");
}

/// What git answers in `root`; None if it is not there or refuses.
pub(crate) fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(["-c", "safe.directory=*"])
        .args(args)
        .current_dir(root)
        .output();
    let out = out.ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The rules whose total is above what it was before this change. A file that
/// moves takes its number along; a rule that is new has no before.
pub fn risen() -> Vec<String> {
    let before = std::env::var("DAEDALUS_GUARDS_BEFORE").unwrap_or_else(|_| "HEAD".into());
    // No git, or no list then: nothing to compare with.
    let Some(old) = git(
        &root(),
        &["show", &format!("{before}:agent/guards/exceptions.json")],
    ) else {
        return Vec::new();
    };
    let old = list(&old);
    let new = list(&std::fs::read_to_string(file()).expect("exceptions.json"));
    rose(&old, &new)
}

fn rose(old: &List, new: &List) -> Vec<String> {
    let total = |files: &BTreeMap<String, u64>| files.values().sum::<u64>();
    new.iter()
        .filter_map(|(rule, files)| {
            let (was, is) = (total(old.get(rule)?), total(files));
            (is > was).then(|| format!("{rule}: {is} exceptions, {was} before"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(all: &[(&str, u64)]) -> Files {
        let one = |&(file, count): &(&str, u64)| {
            let lines = vec!["1: it".into()];
            (file.to_string(), Found { count, lines })
        };
        all.iter().map(one).collect()
    }

    fn known(all: &[(&str, u64)]) -> BTreeMap<String, u64> {
        all.iter().map(|&(f, n)| (f.to_string(), n)).collect()
    }

    #[test]
    fn more_fails_and_so_does_an_entry_nobody_needs() {
        let list = known(&[("a.rs", 2), ("b.rs", 1)]);
        assert!(compare(&list, &found(&[("a.rs", 2), ("b.rs", 1)])).is_empty());
        let more = compare(&list, &found(&[("a.rs", 3), ("b.rs", 1), ("c.rs", 1)]));
        assert_eq!(more[0], "a.rs: 3 where 2 may be");
        assert_eq!(more[2], "c.rs: 1 where 0 may be");
        let fewer = compare(&list, &found(&[("a.rs", 1)]));
        assert_eq!(fewer.len(), 2);
        assert_eq!(fewer[1], "b.rs: 0 now, 1 in the list");
    }

    #[test]
    fn a_total_never_rises_and_a_file_may_move() {
        let of = |files: &[(&str, u64)]| List::from([("size".to_string(), known(files))]);
        let old = of(&[("a.rs", 2)]);
        assert!(rose(&old, &of(&[("moved.rs", 2)])).is_empty());
        assert_eq!(rose(&old, &of(&[("a.rs", 3)])).len(), 1);
        assert!(rose(&List::new(), &of(&[("a.rs", 3)])).is_empty());
    }
}
