//! A plan in a file that an older agent may read after us.
//!
//! An update that does not stay leaves our files to the agent before it. One
//! that does not know the word `keyed` (`Who::Keyed`) refuses the whole file
//! with it. So no file has it in a plan: there the app is open to its person's
//! devices, which is how such an agent opens it. Which apps are `keyed` is said
//! beside the plan, where that agent reads past what it does not know. It
//! writes the file again without that: what it was asked meanwhile counts, and
//! the app stays closed to the internet.
//!
//! **Every file with a plan or an app of one goes through here**, whole: it is
//! searched for routes, so a new field is found too.

use std::collections::BTreeSet;

use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

/// Where a file says it, unless it says it elsewhere itself.
const BESIDE: &str = "keyed";

/// Calls `on` with every route in `all` and the way there. What is in a list is
/// known by its `id`, where it has one: its place changes.
fn routes(all: &mut Value, at: &str, on: &mut impl FnMut(&str, &mut Value)) {
    let below = |name: &str| format!("{at}/{name}");
    match all {
        Value::Object(fields) => {
            for (name, value) in fields {
                if name == "route" && value.is_object() {
                    on(at, value);
                } else {
                    routes(value, &below(name), on);
                }
            }
        }
        Value::Array(items) => {
            for (n, value) in items.iter_mut().enumerate() {
                let id = value["id"].as_str().map(String::from);
                routes(value, &below(&id.unwrap_or(n.to_string())), on);
            }
        }
        _ => {}
    }
}

/// Takes the word out of `all`, and says where it was.
pub fn aside(all: &mut Value) -> BTreeSet<String> {
    let mut keyed = BTreeSet::new();
    routes(all, "", &mut |at, route| {
        if route["who"] == "keyed" {
            // Absent, it is the person's devices.
            route.as_object_mut().map(|r| r.remove("who"));
            keyed.insert(at.into());
        }
    });
    keyed
}

/// Puts it back there, where nobody said another word since.
pub fn back(all: &mut Value, keyed: &BTreeSet<String>) {
    routes(all, "", &mut |at, route| {
        if keyed.contains(at) && route.get("who").is_none() {
            route["who"] = json!("keyed");
        }
    });
}

/// `it` as a file has it. Its type lets fields pass that it does not know.
pub fn write(it: &impl Serialize) -> serde_json::Result<Value> {
    let mut all = serde_json::to_value(it)?;
    let keyed = aside(&mut all);
    if !keyed.is_empty() {
        all[BESIDE] = json!(keyed);
    }
    Ok(all)
}

pub fn read<T: DeserializeOwned>(mut all: Value) -> serde_json::Result<T> {
    let keyed = all.as_object_mut().and_then(|all| all.remove(BESIDE));
    if let Some(keyed) = keyed {
        back(&mut all, &serde_json::from_value(keyed)?);
    }
    serde_json::from_value(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_is_beside_the_plan_and_comes_back_where_it_was() {
        let route = |who: Option<&str>| match who {
            Some(who) => json!({"name": "a.example.org", "who": who}),
            None => json!({"name": "a.example.org"}),
        };
        let all = json!({
            "runs": {"apps": {"a": {"route": route(Some("keyed"))}, "b": {"route": route(None)}}},
            "copies": [
                {"id": "x", "was": {"route": route(Some("keyed"))}},
                {"id": "y", "was": {"route": route(Some("everyone"))}},
            ],
        });
        let mut text = write(&all).unwrap();
        assert_eq!(text["keyed"], json!(["/copies/x/was", "/runs/apps/a"]));
        assert_eq!(text["runs"]["apps"]["a"]["route"], route(None));
        assert_eq!(read::<Value>(text.clone()).unwrap(), all);
        // Another order in the list, and another word said since.
        text["copies"].as_array_mut().unwrap().reverse();
        text["runs"]["apps"]["a"]["route"] = route(Some("invited"));
        let now: Value = read(text).unwrap();
        assert_eq!(now["copies"][1]["was"]["route"]["who"], "keyed");
        assert_eq!(now["copies"][0]["was"]["route"]["who"], "everyone");
        assert_eq!(now["runs"]["apps"]["a"]["route"]["who"], "invited");
        // Nothing to say is not said.
        assert!(write(&json!({"apps": {}})).unwrap().get("keyed").is_none());
    }
}
