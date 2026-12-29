//! The list: the site's `tools.json`. Which tool, which version with its
//! fingerprints, on which computers. The home writes it; each computer gets
//! its own lines of it (`of`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use daedalus_pins::{Release, Thing, FORMAT};

/// The home's own line under `computers`: it has no id of its own there.
pub const HOME: &str = "home";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    pub format: u32,
    pub things: BTreeMap<String, Entry>,
}

impl Default for List {
    fn default() -> Self {
        Self {
            format: FORMAT,
            things: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The one before is there to go back to.
    #[serde(flatten)]
    pub thing: Thing,
    /// The computers that have it, by id (`HOME` for the home).
    pub computers: BTreeMap<String, Mode>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Put there where the tool is not there yet.
    #[default]
    Install,
    /// A person handed over the copy that was there.
    TakeOver,
}

/// One change to the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Change {
    /// Each tool to that version, everywhere it is.
    Update { tools: BTreeMap<String, String> },
    /// The tool back to the version before, everywhere it is.
    Back { tool: String },
    /// The tool on one more computer; `version` where the list has none.
    Add {
        tool: String,
        computer: String,
        #[serde(default)]
        mode: Mode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        version: Option<String>,
    },
    /// The tool no longer looked after on that computer.
    Remove { tool: String, computer: String },
}

/// What a computer is told of one tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wanted {
    pub tool: String,
    #[serde(flatten)]
    pub release: Release,
    pub mode: Mode,
}

/// A computer's id as `computers` has it.
pub fn valid_computer(id: &str) -> bool {
    id == HOME || (id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

impl List {
    pub fn read(text: &[u8]) -> Result<Self, String> {
        let list: Self = serde_json::from_slice(text).map_err(|e| format!("tools.json: {e}"))?;
        list.check()?;
        Ok(list)
    }

    pub fn check(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("tools.json has format {}", self.format));
        }
        for (id, e) in &self.things {
            let at = |m: String| format!("{id}: {m}");
            if crate::find(id).is_none() {
                return Err(at("there is no file for this tool".into()));
            }
            e.thing.check().map_err(at)?;
            if let Some(c) = e.computers.keys().find(|c| !valid_computer(c)) {
                return Err(at(format!("{c:?} is not a computer")));
            }
        }
        Ok(())
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out = serde_json::to_vec_pretty(self).unwrap_or_default();
        out.push(b'\n');
        out
    }

    /// The computer's own lines.
    pub fn of(&self, computer: &str) -> Vec<Wanted> {
        let mine = |(id, e): (&String, &Entry)| {
            Some(Wanted {
                tool: id.clone(),
                mode: *e.computers.get(computer)?,
                release: e.thing.now.clone(),
            })
        };
        self.things.iter().filter_map(mine).collect()
    }

    /// The versions a change needs that the list does not hold, by tool:
    /// looked up at the makers before `change`.
    pub fn needs(&self, change: &Change) -> BTreeMap<String, String> {
        match change {
            Change::Update { tools } => tools
                .iter()
                .filter(|(id, v)| {
                    self.things
                        .get(*id)
                        .is_none_or(|e| e.thing.now.version != **v)
                })
                .map(|(id, v)| (id.clone(), v.clone()))
                .collect(),
            Change::Add {
                tool,
                version: Some(v),
                ..
            } if !self.things.contains_key(tool) => [(tool.clone(), v.clone())].into(),
            _ => BTreeMap::new(),
        }
    }

    /// The list after `change`, with what `needs` asked for in `found`.
    pub fn changed(
        &self,
        change: &Change,
        found: &BTreeMap<String, Release>,
    ) -> Result<Self, String> {
        let mut next = self.clone();
        let entry = |list: &Self, id: &str| {
            list.things
                .get(id)
                .cloned()
                .ok_or_else(|| format!("{id} is not on the list"))
        };
        match change {
            Change::Update { tools } => {
                for id in tools.keys() {
                    let e = entry(&next, id)?;
                    if let Some(r) = found.get(id) {
                        let moved = Entry {
                            thing: Thing {
                                now: r.clone(),
                                before: vec![e.thing.now],
                            },
                            computers: e.computers,
                        };
                        next.things.insert(id.clone(), moved);
                    }
                }
            }
            Change::Back { tool } => {
                let e = entry(&next, tool)?;
                let mut before = e.thing.before.into_iter();
                let before = (before.next())
                    .ok_or_else(|| format!("{tool} has no version before this one"))?;
                let back = Entry {
                    thing: Thing {
                        now: before,
                        before: vec![e.thing.now],
                    },
                    computers: e.computers,
                };
                next.things.insert(tool.clone(), back);
            }
            Change::Add {
                tool,
                computer,
                mode,
                ..
            } => {
                let mut e = match next.things.get(tool) {
                    Some(e) => e.clone(),
                    None => Entry {
                        thing: Thing {
                            now: found
                                .get(tool)
                                .cloned()
                                .ok_or_else(|| format!("no version of {tool} was named"))?,
                            before: vec![],
                        },
                        computers: BTreeMap::new(),
                    },
                };
                e.computers.insert(computer.clone(), *mode);
                next.things.insert(tool.clone(), e);
            }
            Change::Remove { tool, computer } => {
                let mut e = entry(&next, tool)?;
                e.computers.remove(computer);
                if e.computers.is_empty() {
                    next.things.remove(tool);
                } else {
                    next.things.insert(tool.clone(), e);
                }
            }
        }
        next.check()?;
        Ok(next)
    }

    /// Whether the home itself runs something else after this change: only
    /// then does its system have to be built again.
    pub fn home_differs(&self, next: &Self) -> bool {
        self.of(HOME) != next.of(HOME)
    }
}

/// The change in a few words, for the commit and the screen.
pub fn words(change: &Change) -> String {
    let name = |id: &str| crate::find(id).map_or(id.to_string(), |t| t.name.clone());
    match change {
        Change::Update { tools } => tools
            .iter()
            .map(|(id, v)| format!("{} {v}", name(id)))
            .collect::<Vec<_>>()
            .join(", "),
        Change::Back { tool } => format!("{} back to the version before", name(tool)),
        Change::Add { tool, .. } => format!("{} on one more computer", name(tool)),
        Change::Remove { tool, .. } => format!("{} on one computer less", name(tool)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::Print;

    const MAC: &str = "07122fc9eb01b748";

    fn release(v: &str) -> Release {
        Release {
            version: v.into(),
            builds: [(
                "linux-x64".to_string(),
                Print {
                    digest: format!("sha256:{}", "ab".repeat(32)),
                    size: 10,
                    unpacked: None,
                },
            )]
            .into(),
            ..Default::default()
        }
    }
    fn found(v: &str) -> BTreeMap<String, Release> {
        [("codex".to_string(), release(v))].into()
    }
    fn add(computer: &str, mode: Mode) -> Change {
        Change::Add {
            tool: "codex".into(),
            computer: computer.into(),
            mode,
            version: Some("1.0.0".into()),
        }
    }
    fn update(v: &str) -> Change {
        Change::Update {
            tools: [("codex".to_string(), v.to_string())].into(),
        }
    }

    #[test]
    fn a_tool_is_added_moved_and_taken_back_everywhere_at_once() {
        let empty = List::default();
        let first = add(HOME, Mode::Install);
        assert_eq!(empty.needs(&first)["codex"], "1.0.0");
        let list = empty.changed(&first, &found("1.0.0")).unwrap();
        assert!(empty.home_differs(&list));
        // On the list already: nothing to look up, and the home is untouched.
        let second = add(MAC, Mode::TakeOver);
        assert!(list.needs(&second).is_empty());
        let both = list.changed(&second, &BTreeMap::new()).unwrap();
        assert!(!list.home_differs(&both));
        assert_eq!(both.of(MAC)[0].mode, Mode::TakeOver);

        assert!(both.needs(&update("1.0.0")).is_empty());
        let moved = both.changed(&update("1.1.0"), &found("1.1.0")).unwrap();
        for c in [HOME, MAC] {
            assert_eq!(moved.of(c)[0].release.version, "1.1.0");
        }
        let back = Change::Back {
            tool: "codex".into(),
        };
        let old = moved.changed(&back, &BTreeMap::new()).unwrap();
        assert_eq!(old.of(MAC)[0].release, release("1.0.0"));
        // And forward again.
        let new = old.changed(&back, &BTreeMap::new()).unwrap();
        assert_eq!(new, moved);
        assert!(both.changed(&back, &BTreeMap::new()).is_err());
        assert_eq!(List::read(&moved.write()).unwrap(), moved);
    }

    #[test]
    fn a_computer_taken_off_loses_only_its_line() {
        let list = List::default()
            .changed(&add(HOME, Mode::Install), &found("1.0.0"))
            .unwrap()
            .changed(&add(MAC, Mode::Install), &BTreeMap::new())
            .unwrap();
        let off = |c: &str| Change::Remove {
            tool: "codex".into(),
            computer: c.into(),
        };
        let one = list.changed(&off(MAC), &BTreeMap::new()).unwrap();
        assert!(one.of(MAC).is_empty() && one.of(HOME).len() == 1);
        let none = one.changed(&off(HOME), &BTreeMap::new()).unwrap();
        assert!(none.things.is_empty());
    }

    #[test]
    fn a_list_that_is_wrong_is_not_read() {
        let good = String::from_utf8(
            List::default()
                .changed(&add(MAC, Mode::Install), &found("1.0.0"))
                .unwrap()
                .write(),
        )
        .unwrap();
        assert!(List::read(good.as_bytes()).is_ok());
        for (from, to) in [
            ("\"codex\"", "\"unknown\""),
            ("1.0.0", "../1.0.0"),
            (MAC, "my mac"),
            (&"ab".repeat(32), "ab"),
            ("\"format\": 1", "\"format\": 2"),
            ("\"install\"", "\"replace\""),
        ] {
            assert!(good.contains(from), "{from}");
            assert!(
                List::read(good.replace(from, to).as_bytes()).is_err(),
                "{to}"
            );
        }
    }
}
