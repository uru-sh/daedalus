//! What 0.50 and 0.51 say and keep, in the words of today and back. There an
//! app had an order of its own, one at a time, and the computer that keeps the
//! home had a list of names (`site/modules.json`). No other code knows these
//! words, and all of it goes when no computer needs it.
//!
//! | theirs | ours |
//! |---|---|
//! | `talk::RUN`: an order, and how it stands | a list with one line, and its answer |
//! | `placed.json`: a row with its order | a row with what is wanted of it |
//! | `containers/orders.json`: one order | a line for each app it named |
//! | `site/modules.json` of a home without NixOS | rows of the first computer |

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context, Result};
use daedalus_core::meeting::signed::{self, Bytes32};
use daedalus_plan::document::Plan;
use daedalus_plan::{older, rows};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::{Answer, Is, Line, Seen, Values, Wants, Word};
use crate::identity::Identity;
use crate::util::{write_atomic, Access};

const WHAT: &[u8] = b"order/1";
/// The longest signed order, and the longest answer.
pub const ORDER: usize = 4 << 20;
pub const SAID: usize = 16 << 10;

#[derive(Serialize, Deserialize)]
pub struct Order {
    /// Who signed it.
    pub by: Bytes32,
    pub number: u64,
    /// A plan with the app that is to run: none when it goes.
    pub put: Value,
    #[serde(default)]
    pub going: BTreeSet<String>,
    #[serde(default)]
    pub delete: BTreeSet<String>,
    #[serde(default)]
    pub values: Values,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stand {
    /// Being carried out; `said` is what it does.
    Doing,
    Done,
    /// It will not be, and nothing of it was started.
    Refused,
    /// Not now: the home says it again.
    Later,
    /// A newer order was taken there before it.
    Old,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub number: u64,
    pub stand: Stand,
    #[serde(default)]
    pub said: String,
    /// The apps of the order that keep something at the computer, once it is
    /// done or refused.
    #[serde(default)]
    pub kept: BTreeSet<String>,
}

impl Order {
    pub fn sign(&self, home: &Identity, computer: &[u8; 32]) -> Result<String> {
        signed::sign(home, WHAT, computer, self)
    }
    pub fn open(text: &str, computer: &[u8; 32]) -> Result<Self> {
        signed::open(text, ORDER, WHAT, computer, |o: &Self| o.by.0)
    }

    /// One line of a list for a computer with the Daedalus `theirs`, or why it
    /// cannot have it.
    pub fn of(line: &Line, by: Bytes32, theirs: &str, values: &Values) -> Result<Self, String> {
        let app = rows::app_of(&line.thing).ok_or("not an app")?.to_string();
        let number = line.since;
        let only = |yes: bool| yes.then(|| app.clone()).into_iter().collect();
        let (put, goes) = match &line.wants {
            Wants::Plan(plan) => (Plan::read(plan)?, false),
            Wants::Off => (crate::node::containers::nothing(""), true),
            Wants::Stays => return Err("There is nothing to order".into()),
        };
        Ok(Self {
            by,
            number,
            put: put.for_daedalus(Some(theirs), number)?,
            going: only(goes),
            delete: only(goes && line.forget),
            values: (values.get_key_value(&app))
                .map(|(app, v)| (app.clone(), v.clone()))
                .into_iter()
                .collect(),
        })
    }

    /// The apps it names, each as a line. One that runs keeps the number its
    /// home has here.
    pub fn lines(&self) -> Vec<Line> {
        let puts = self.put[APPS].as_object().into_iter().flatten();
        let puts = puts.map(|(app, _)| (app, Wants::Plan(self.put.clone())));
        let goes = self.going.union(&self.delete).map(|app| (app, Wants::Off));
        puts.chain(goes)
            .map(|(app, wants)| Line {
                thing: rows::app(app, app),
                home: 0,
                since: self.number,
                wants,
                forget: self.delete.contains(app),
                had: None,
            })
            .collect()
    }
}

impl Said {
    /// How the order of `lines` stands, as `answer` has it.
    pub fn of(lines: &[Line], answer: &Answer) -> Self {
        let its = |s: &&Seen| lines.iter().any(|l| l.thing == s.thing);
        let one = answer.seen.iter().find(its);
        let puts = lines.iter().any(|l| matches!(l.wants, Wants::Plan(_)));
        let next = || one.and_then(|s| s.next.clone()).unwrap_or_default();
        let (stand, said) = match (&answer.why, one) {
            (Some(why), _) => (
                match why.word {
                    Word::Busy => Stand::Doing,
                    Word::Old => Stand::Old,
                    _ => Stand::Later,
                },
                why.says.clone(),
            ),
            (None, None) => (Stand::Refused, "It named no app.".into()),
            (None, Some(s)) => match (&s.why, s.is) {
                (Some(why), is) if is.moves() => (Stand::Later, why.says.clone()),
                (Some(why), _) => (Stand::Refused, why.says.clone()),
                (None, is) if is.moves() => (Stand::Doing, next()),
                (None, Is::Off) if puts => (Stand::Refused, "It was taken off there.".into()),
                (None, _) => (Stand::Done, next()),
            },
        };
        let keeps = one.filter(|s| s.keeps).and_then(|s| rows::app_of(&s.thing));
        Self {
            number: answer.number,
            stand,
            said,
            kept: keeps.map(String::from).into_iter().collect(),
        }
    }

    /// The same as today's computer says it. `ran`: the app ran there before.
    pub fn seen(self, line: &Line, ran: bool) -> Seen {
        let puts = matches!(line.wants, Wants::Plan(_));
        let not = if ran { Is::Runs } else { Is::Stuck };
        let (is, word) = match (self.stand, puts) {
            (Stand::Doing, true) => (Is::Coming, None),
            (Stand::Doing, false) => (Is::Leaving, None),
            (Stand::Later, true) => (Is::Coming, Some(Word::Other)),
            (Stand::Later, false) => (Is::Leaving, Some(Word::Other)),
            (Stand::Done, true) => (Is::Runs, None),
            (Stand::Done, false) => (Is::Off, None),
            (Stand::Refused, _) => (not, Some(Word::Failed)),
            (Stand::Old, _) => (not, Some(Word::Old)),
        };
        let says = self.said;
        Seen {
            thing: line.thing.clone(),
            of: self.number,
            is,
            keeps: rows::app_of(&line.thing).is_some_and(|app| self.kept.contains(app)),
            why: word.map(|w| w.says(says.clone())),
            next: Some(says).filter(|s| word.is_none() && !s.is_empty()),
            here: None,
        }
    }
}

// ── the files ─────────────────────────────────────────────────────────────

const PLACED: &str = "placed.json";
const ORDERS: &str = "containers/orders.json";
const MODULES: &str = "home/site/modules.json";
/// The version of `placed.json` that has what is wanted; before it had none.
pub const VERSION: u32 = 2;

const APPS: &str = "apps";
/// The ones a home without NixOS had before it wrote down whose an app is.
/// They were ours; any other was its own.
const WERE_OURS: [&str; 4] = ["chat", "metube", "myspeed", "stirling-pdf"];

/// None: there is no such file, or it is no JSON, which is for its reader to
/// refuse.
fn read(file: &Path) -> Result<Option<Value>> {
    match std::fs::read(file) {
        Ok(text) => Ok(serde_json::from_slice(&text).ok()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| file.display().to_string()),
    }
}

fn write(file: &Path, all: &Value) -> Result<()> {
    write_atomic(file, &serde_json::to_vec(all)?, Access::Private)
        .with_context(|| file.display().to_string())
}

fn each(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}

fn thing(app: &str) -> String {
    rows::app(app, app)
}

/// The files of the data folder in the words of today. Cut anywhere, the next
/// start does what is left.
pub fn files(data: &Path) -> Result<()> {
    let file = data.join(ORDERS);
    if let Some(was) = read(&file)?.filter(|all| all.get("lines").is_none()) {
        write(&file, &lines(&was))?;
    }
    let (file, picks) = (data.join(PLACED), data.join(MODULES));
    let was = read(&file)?;
    // One that cannot be read says so to its reader, and the picks wait for it.
    if was.is_none() && file.try_exists()? {
        return Ok(());
    }
    let new = was.as_ref().is_some_and(|all| all["version"].is_u64());
    let mut all = match was {
        Some(all) if new => all,
        was => rows_of(&was.unwrap_or(json!({}))),
    };
    let its = read(&picks)?;
    if let Some(its) = &its {
        with_picks(&mut all, its);
    }
    if its.is_some() || (!new && file.try_exists()?) {
        write(&file, &all)?;
    }
    if its.is_some() {
        std::fs::remove_file(&picks).context(MODULES)?;
    }
    Ok(())
}

/// The old words again, for the agent an update goes back to.
pub fn files_back(data: &Path) -> Result<()> {
    let file = data.join(ORDERS);
    if let Some(all) = read(&file)?.filter(|all| all.get("lines").is_some()) {
        write(&file, &old(order(&all)))?;
    }
    let file = data.join(PLACED);
    let Some(all) = read(&file)?.filter(|all| all["version"].is_u64()) else {
        return Ok(());
    };
    // Its picks first: the old agent finds them, or this runs again.
    let picks = data.join(MODULES);
    if picks.parent().is_some_and(Path::is_dir) {
        write(&picks, &picks_of(&all))?;
    }
    write(&file, &old(orders_of(&all)))
}

fn old(mut all: Value) -> Value {
    older::back(&mut all, 1);
    all
}

/// One order at a time, as the lines of the apps it ever named.
fn lines(was: &Value) -> Value {
    let number = was["number"].as_u64().unwrap_or(0);
    let mut all = Map::new();
    for app in was[APPS].as_array().into_iter().flatten() {
        let Some(app) = app.as_str() else { continue };
        let runs = was["runs"][APPS].get(app).is_some();
        let is = if runs { Is::Runs } else { Is::Off };
        let line = json!({ "thing": thing(app), "since": number, "is": is });
        all.insert(app.into(), line);
    }
    let doing = &was["doing"];
    let carry = &doing["carry"];
    let has = |list: &str, app: &str| {
        let list = carry[list].as_array();
        list.is_some_and(|l| l.iter().any(|a| a == app))
    };
    let puts = each(&carry["put"][APPS]).map(|(app, _)| (app.clone(), true));
    let goes = carry["going"].as_array().into_iter().flatten();
    let goes = goes.filter_map(|app| Some((app.as_str()?.to_string(), false)));
    for (app, comes) in puts.chain(goes) {
        let brought = doing["brought"].as_array().into_iter().flatten();
        let brought = brought.filter(|b| b[0] == app.as_str()).map(|b| &b[1]);
        let line = json!({
            "thing": thing(&app),
            "since": number,
            "is": if comes { Is::Coming } else { Is::Leaving },
            "plan": if comes { carry["put"].clone() } else { Value::Null },
            "forget": has("delete", &app),
            "fresh": has("fresh", &app),
            "brought": brought.collect::<Vec<_>>(),
            "tries": doing["tries"],
        });
        all.insert(app, line);
    }
    json!({ "number": number, "off": was["left"], "lines": all, "runs": was["runs"] })
        .as_object()
        .map(|m| {
            m.clone()
                .into_iter()
                .filter(|(_, v)| !v.is_null())
                .collect()
        })
        .unwrap_or_default()
}

/// The line that is worked on, or else the last one done, as the one order.
fn order(all: &Value) -> Value {
    let since = |line: &Value| line["since"].as_u64().unwrap_or(0);
    let moves = |line: &Value| line["is"] == "coming" || line["is"] == "leaving";
    let begun = each(&all["lines"]).filter(|(_, l)| moves(l) && l["why"].is_null());
    let begun = begun.min_by_key(|(_, l)| (l["tries"] == 0, since(l)));
    let settled = each(&all["lines"]).filter(|(_, l)| !moves(l));
    let last = settled.max_by_key(|(_, l)| since(l));
    let doing = begun.map(|(app, line)| {
        let this = |yes: bool| if yes { json!([app]) } else { json!([]) };
        let nothing =
            json!({ "version": 4, "machine": "", "homes": {}, "timezone": null, (APPS): {} });
        let goes = line["plan"].is_null();
        let brought = line["brought"].as_array().into_iter().flatten();
        json!({
            "carry": {
                "put": if goes { nothing } else { line["plan"].clone() },
                "going": this(goes),
                "delete": this(line["forget"] == true),
                "fresh": this(line["fresh"] == true),
            },
            "tries": line["tries"],
            "brought": brought.map(|name| json!([app, name])).collect::<Vec<_>>(),
        })
    });
    let answer = last.filter(|_| begun.is_none()).map(|(_, line)| {
        let stand = if line["why"].is_null() {
            Stand::Done
        } else {
            Stand::Refused
        };
        json!([stand, line["why"]["says"].as_str().unwrap_or_default()])
    });
    json!({
        "number": begun.or(last).map_or(0, |(_, line)| since(line)),
        "doing": doing,
        "answer": answer,
        (APPS): each(&all["lines"]).map(|(app, _)| app).collect::<Vec<_>>(),
        "runs": all["runs"],
        "left": all["off"],
    })
}

/// The rows of before, each with its last order.
fn rows_of(was: &Value) -> Value {
    let (mut apps, mut lists) = (Map::new(), BTreeMap::<String, (u64, bool)>::new());
    for (app, row) in each(was) {
        let order = &row["order"];
        let waits = !order.is_null();
        let done = row["done"].as_u64().unwrap_or(0);
        let since = order["number"].as_u64().unwrap_or(done);
        let (runs, data) = (row["runs"] == true, row["data"] == true);
        let is = match (runs, data) {
            (true, _) => Is::Runs,
            (_, true) => Is::Off,
            _ => Is::Stuck,
        };
        let why = row["refused"].as_str().map(|says| Word::Failed.says(says));
        let new = json!({
            "name": row["name"], "on": row["on"], "only": row["only"],
            "wanted": if waits { !order["put"].is_null() } else { is != Is::Off },
            "plan": order["put"], "delete": order["delete"] == true,
            "values": if waits { order["values"].clone() } else { json!({}) },
            "since": since, "sent": order["sent"] == true, "done": done,
            "is": is, "why": why, "next": row["said"],
            "runs": runs, "data": data,
            "entered": row["entered"], "mark": row["mark"],
        });
        let new = each(&new).filter(|(_, v)| !v.is_null());
        apps.insert(
            app.clone(),
            new.map(|(k, v)| (k.clone(), v.clone())).collect(),
        );
        let list = lists.entry(row["on"]["id"].as_str().unwrap_or_default().into());
        let (number, due) = list.or_default();
        *number = since.max(*number);
        *due |= waits;
    }
    let lists = lists.into_iter().map(|(id, (number, due))| {
        let (number, done) = if due {
            (number + 1, 0)
        } else {
            (number, number)
        };
        (id, json!({ "number": number, "done": done }))
    });
    json!({ "version": VERSION, "lists": lists.collect::<Map<_, _>>(), (APPS): apps, "whose": {} })
}

/// The apps that were on at the first computer. What they are to run is made
/// from their folders (controller/placed/own.rs); one that has a row is there.
fn with_picks(all: &mut Value, picks: &Value) {
    for (app, pick) in each(&picks["modules"]) {
        let from = match &pick["from"] {
            Value::Null if WERE_OURS.contains(&app.as_str()) => "daedalus",
            from if from == "daedalus" => "daedalus",
            // A word nobody knows: ours never takes the place of theirs.
            _ => "own",
        };
        all["whose"][app] = json!(from);
        if pick["enabled"] == true && all[APPS][app].is_null() {
            all[APPS][app] = json!({
                "name": app, "wanted": true, "since": 0, "done": 0, "is": Is::Coming,
                "on": { "id": "first", "key": Bytes32([0; 32]), "name": "" },
            });
        }
    }
}

fn picks_of(all: &Value) -> Value {
    let first = |app: &str| {
        let row = &all[APPS][app];
        row["on"]["id"] == "first" && row["wanted"] == true
    };
    let of = each(&all["whose"]);
    let of = of.map(|(app, from)| (app.clone(), json!({ "enabled": first(app), "from": from })));
    json!({
        "managedBy": daedalus_names::HOME, "version": 1, "modules": of.collect::<Map<_, _>>(),
    })
}

fn orders_of(all: &Value) -> Value {
    let others = each(&all[APPS]).filter(|(_, r)| r["on"]["id"] != "first");
    let row = |(app, r): (&String, &Value)| {
        let waits = r["since"].as_u64() > r["done"].as_u64();
        let order = json!({
            "number": r["since"], "sent": r["sent"], "delete": r["delete"], "values": r["values"],
            "put": if r["wanted"] == true { r["plan"].clone() } else { Value::Null },
        });
        let row = json!({
            "name": r["name"], "on": r["on"], "only": r["only"], "runs": r["runs"],
            "data": r["data"], "done": r["done"], "entered": r["entered"], "mark": r["mark"],
            "order": if waits { order } else { Value::Null },
            "refused": if waits { Value::Null } else { r["why"]["says"].clone() },
            "said": r["next"],
        });
        (app.clone(), row)
    };
    Value::Object(others.map(row).collect())
}

#[cfg(all(test, feature = "controller"))]
mod tests;
