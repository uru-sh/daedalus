//! The apps of the computer that keeps the home, where NixOS does not make it.
//! What one is to run is made from its folder (home/apps.rs), and it keeps the
//! images that are there: another version comes with an update alone.

use std::collections::{BTreeMap, BTreeSet};

use daedalus_core::meeting::signed::Bytes32;
use daedalus_folders::From as Whose;
use daedalus_plan::document::Plan;

use super::{Answers, Computer, Disks, Images, Is, Places, Put, Why, DAEDALUS};
use crate::controller::homes;

/// An app that is wanted here: how it stands, why, and what was said last.
pub type Own = (Is, Option<Why>, Answers);

/// What the folder of an app says.
pub enum Folder {
    /// What it is to run.
    Right(Box<Plan>),
    /// Why it stays as it stands.
    Wrong(String),
    /// This home has none any more.
    Gone,
}

impl Places {
    /// Every app that is wanted on the first computer, and how it stands.
    pub fn owns(&self) -> Result<BTreeMap<String, Own>, String> {
        let rows = self.held().kept()?.apps.clone();
        let own = rows.into_iter();
        let own = own.filter(|(_, r)| r.on.is_first() && r.wanted);
        let own = own.map(|(app, r)| {
            let (is, _, why) = self.stands(&app, &r);
            (app, (is, why, r.said().clone()))
        });
        Ok(own.collect())
    }

    /// What was said last to each app of the first computer, also to one that
    /// is off.
    pub fn said_here(&self) -> Result<BTreeMap<String, Answers>, String> {
        let rows = self.held().kept()?.apps.clone().into_iter();
        let here = rows.filter(|(_, r)| r.on.is_first());
        Ok(here.map(|(app, r)| (app, r.said().clone())).collect())
    }

    /// The disks picked for each app of the first computer, as said last.
    pub fn picked_here(&self) -> Result<BTreeMap<String, Disks>, String> {
        let rows = self.held().kept()?.apps.clone().into_iter();
        let here = rows.filter(|(_, r)| r.on.is_first());
        Ok(here.map(|(app, r)| (app, r.disks)).collect())
    }

    /// What was said last of `app`, the disks picked for it, and the images it
    /// was last known to have.
    pub fn last(&self, app: &str) -> Result<(Answers, Disks, Images), String> {
        let held = self.held();
        let row = held.kept()?.apps.get(app).filter(|r| r.on.is_first());
        let images = |r: &super::Row| r.images.clone().unwrap_or_default();
        let last = row.map(|r| (r.said().clone(), r.disks.clone(), images(r)));
        Ok(last.unwrap_or_default())
    }

    /// `app` runs on the first computer from now on; or again, after something
    /// went wrong or with other answers.
    pub fn put_here(
        &self,
        app: &str,
        (plan, answers, disks): (Plan, Answers, Disks),
        whose: Whose,
        by: &str,
    ) -> Result<(), String> {
        let own = self.own.get().ok_or("Daedalus is still starting.")?;
        let put = Put {
            app: app.into(),
            on: Computer {
                id: homes::FIRST.into(),
                key: Bytes32(*own.me()),
                name: crate::core::facts::hostname(),
            },
            plan,
            values: BTreeMap::new(),
            only: None,
            answers,
            disks,
            by: by.into(),
        };
        self.chosen(put, Some(whose))
    }

    /// Whose the apps in `own` are is written down: ours never takes the place
    /// of one of theirs, nor the data it left.
    pub fn theirs(&self, own: &BTreeSet<String>) {
        self.change(|kept| {
            let had = kept.whose.len();
            for app in own {
                kept.whose.entry(app.clone()).or_insert(Whose::Own);
            }
            kept.whose.len() > had
        });
    }

    /// The folders of the home against what is wanted here: an app whose folder
    /// is gone stops, and comes back with it.
    pub(super) fn look(&self, folder: fn(&Places, &str, &Answers) -> Folder) -> Result<(), String> {
        let table = self.homes.table()?;
        let rows = self.held().kept()?.apps.clone();
        for (app, row) in rows.into_iter().filter(|(_, r)| r.on.is_first()) {
            let says = match table.of(&app).is_first() {
                true => folder(self, &app, row.said()),
                false => Folder::Gone,
            };
            match says {
                Folder::Right(plan) if row.wanted && (row.gone || row.plan.is_none()) => {
                    let whose = self.held().kept()?.whose.get(&app).copied();
                    let put = (*plan, row.said().clone(), row.disks.clone());
                    self.put_here(&app, put, whose.unwrap_or(Whose::Own), DAEDALUS)?;
                }
                Folder::Gone if !row.gone => {
                    let mut held = self.held();
                    let mut kept = held.kept()?.clone();
                    self.leaves(&mut kept, &row.on, &app)?;
                    if let Some(row) = kept.apps.get_mut(&app) {
                        row.gone = true;
                    }
                    self.keep(&mut held, kept)?;
                }
                Folder::Right(_) if row.gone => {
                    self.change(|kept| {
                        if let Some(list) = kept.lists.get_mut(&row.on.id) {
                            list.gone.remove(&app);
                        }
                        kept.apps.get_mut(&app).map(|r| r.gone = false).is_some()
                    });
                }
                Folder::Wrong(why) => tracing::warn!(app, why, "placed: left as it stands"),
                _ => {}
            }
        }
        Ok(())
    }
}
