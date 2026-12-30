//! `homes.list`: what lives on which computer (card 18.6). The apps of the
//! first computer are the ones that are on there; those of the others, the
//! ones a person put there; the numbers, from the home's table.
use super::super::operations::{ignored, output, Context, OpError};
use super::super::{deploy, infrastructure, own_home};
use super::{known, placing, work, Boxed, Known};
use crate::controller::homes::Table;
use crate::controller::placed::Placed;
use crate::controller::placing::{Placing, There};
use crate::list::Is;
use serde::Serialize;
use serde_json::Value;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LivesWhere {
    /// The first computer, then the others by name.
    computers: Vec<LivesOn>,
    /// The table cannot be read: nothing is put anywhere until it can.
    problem: Option<String>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LivesOn {
    /// None: the first computer, which keeps the settings.
    id: Option<String>,
    name: String,
    /// It has a database that its apps share.
    database: bool,
    /// Its apps open through a door of its own.
    door: bool,
    apps: Vec<LivesApp>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LivesApp {
    app: String,
    name: String,
    /// Its parts, when it has more than one.
    parts: Vec<String>,
    /// Only its data is there.
    off: bool,
    /// How often it moved to another computer.
    moved: u32,
}

/// What the first computer has beside the apps of the catalog.
struct First {
    database: bool,
    door: bool,
    /// The apps the home builds itself.
    own: Vec<String>,
}

fn parts(placing: &Placing, app: &str) -> Vec<String> {
    let all = placing.apps.get(app).map(|a| a.parts());
    all.filter(|p| p.len() > 1).unwrap_or_default()
}

fn lives(
    placing: &Placing,
    first: First,
    all: &[Known],
    placed: &[Placed],
    table: Result<Table, String>,
) -> LivesWhere {
    let (table, problem) = match table {
        Ok(table) => (table, None),
        Err(why) => (Table::default(), Some(why)),
    };
    let app = |app: &str, name: &str, off: bool| LivesApp {
        app: app.into(),
        name: name.into(),
        parts: parts(placing, app),
        off,
        moved: table.of(app).number.saturating_sub(1),
    };
    // What was refused is not there.
    let placed: Vec<&Placed> = placed.iter().filter(|p| !p.is_nowhere()).collect();
    let is_away = |id: &str| placed.iter().any(|p| p.app == id);
    let here = placing.apps.iter().filter(|(id, _)| !is_away(id));
    let here = here.filter_map(|(id, entry)| {
        let there = placing.at_the_server(id)?;
        Some(app(id, entry.name(), there == There::Data))
    });
    let own = first.own.iter().map(|name| app(name, name, false));
    let mut computers = vec![LivesOn {
        id: None,
        name: placing.computer.clone(),
        database: first.database,
        door: first.door,
        apps: here.chain(own).collect(),
    }];
    let mut others: Vec<LivesOn> = all
        .iter()
        .map(|k| LivesOn {
            id: Some(k.node.id.clone()),
            name: k.name.clone(),
            database: false,
            door: k.runs_apps(),
            apps: Vec::new(),
        })
        .collect();
    // One that left the home and still has something.
    for p in placed.iter().filter(|p| p.gone) {
        if !others.iter().any(|c| c.id.as_deref() == Some(&p.computer)) {
            others.push(LivesOn {
                id: Some(p.computer.clone()),
                name: p.computer_name.clone(),
                ..Default::default()
            });
        }
    }
    for c in &mut others {
        let its = placed.iter().filter(|p| c.id.as_ref() == Some(&p.computer));
        c.apps = its
            .map(|p| app(&p.app, &p.name, p.is == Is::Off))
            .collect();
    }
    others.sort_by_key(|c| c.name.to_lowercase());
    computers.extend(others);
    for c in &mut computers {
        c.apps.sort_by_key(|a| a.name.to_lowercase());
    }
    LivesWhere { computers, problem }
}

async fn first(ctx: &Context) -> Result<First, OpError> {
    if own_home::here() {
        return Ok(First {
            database: false,
            door: true,
            own: Vec::new(),
        });
    }
    let data = infrastructure::read(ctx).await?;
    let has = |what: &str| data.offers.get(what).is_some_and(|o| o.provider.is_some());
    let own = tokio::task::spawn_blocking(deploy::reads::manifest)
        .await
        .map_err(|_| OpError::Failed)??;
    Ok(First {
        database: has("database"),
        door: has("door"),
        own: own.into_iter().map(|a| a.name).collect(),
    })
}

/// Null where the host says nothing of its catalog.
pub(in super::super) fn entry(ctx: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        ignored(value);
        let Some(placing) = placing(ctx).await else {
            return output(&Value::Null);
        };
        let first = first(ctx).await?;
        let found = work(move |registry, record| {
            let placed = record.all(registry).map_err(|_| OpError::Failed)?;
            let all = known(registry);
            Ok(lives(&placing, first, &all, &placed, record.homes.table()))
        });
        output(&found.await?)
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{computer, on, studio};
    use super::*;
    use crate::controller::placing::tests::catalog;

    fn first() -> First {
        First {
            database: true,
            door: true,
            own: vec!["badge".into()],
        }
    }

    fn names(on: &LivesOn) -> Vec<&str> {
        on.apps.iter().map(|a| a.app.as_str()).collect()
    }

    fn table(rows: &str) -> Result<Table, String> {
        Table::read(format!(r#"{{"version": 1, "rows": {rows}}}"#).as_bytes())
    }

    #[test]
    fn every_app_is_under_the_computer_it_lives_on() {
        let all = [studio(), computer(2, "Attic", None)];
        let mut gone = on("c9", "old laptop", Is::Off);
        (gone.app, gone.gone) = ("notes".into(), true);
        let placed = [on("c1", "studio", Is::Runs), gone];
        let app = placed[0].app.as_str();
        let rows = format!(r#"{{"app/{app}#{app}": {{"computer": "c1", "number": 3}}}}"#);
        let said = lives(&catalog(), first(), &all, &placed, table(&rows));
        assert_eq!(said.problem, None);
        let order: Vec<_> = said.computers.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(order[1..], ["Attic", "old laptop", "studio"]);
        let [home, attic, old, studio] = &said.computers[..] else {
            panic!("{order:?}")
        };
        assert!(home.id.is_none() && home.database && home.door);
        assert!(names(home).contains(&"badge"));
        assert!(!names(home).contains(&app));
        assert_eq!((attic.door, names(attic)), (false, vec![]));
        assert!(old.apps[0].off && old.apps[0].app == "notes");
        assert_eq!((studio.door, names(studio)), (true, vec![app]));
        assert_eq!((studio.apps[0].moved, studio.apps[0].off), (2, false));
    }

    #[test]
    fn what_a_computer_refused_is_not_there() {
        let placed = [on("c1", "studio", Is::Stuck)];
        let said = lives(&catalog(), first(), &[studio()], &placed, table("{}"));
        assert!(said.computers[1].apps.is_empty());
    }

    #[test]
    fn a_table_that_cannot_be_read_is_said() {
        let placed = [on("c1", "studio", Is::Runs)];
        let said = lives(&catalog(), first(), &[studio()], &placed, Err("no".into()));
        assert_eq!(said.problem.as_deref(), Some("no"));
        assert_eq!(names(&said.computers[1]), [&placed[0].app]);
    }
}
