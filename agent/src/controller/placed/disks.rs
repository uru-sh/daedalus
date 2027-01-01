//! The disk a person picks for what people bring to an app, before the computer
//! is asked: what cannot be is said at once, with its reason. The computer looks
//! again (node/containers/disks.rs).

use std::collections::BTreeMap;

use crate::list::Disks;
use crate::node::containers::ContainersReport;

/// By folder: a disk's ID, or null for the computer's own.
pub type Picked = BTreeMap<String, Option<String>>;

/// An app and the computer it is put on.
pub struct At<'a> {
    pub app: &'a str,
    pub name: &'a str,
    /// Its folders with what people bring to it.
    pub brings: &'a [String],
    pub computer: &'a str,
    /// What that computer says of its apps.
    pub report: Option<&'a ContainersReport>,
}

impl At<'_> {
    /// Every disk picked for it from now on: as it `was`, and what is said anew.
    pub fn pick(&self, was: Disks, said: Picked) -> Result<Disks, String> {
        let mut all = was;
        for (folder, disk) in said {
            self.may(&folder, disk.as_deref())?;
            match disk {
                Some(disk) => all.insert(folder, disk),
                None => all.remove(&folder),
            };
        }
        // A newer one of the app may bring no such folder any more.
        all.retain(|folder, _| self.brings.contains(folder));
        Ok(all)
    }

    fn may(&self, folder: &str, disk: Option<&str>) -> Result<(), String> {
        let (name, computer) = (self.name, self.computer);
        if !self.brings.iter().any(|b| b == folder) {
            return Err(format!("People bring nothing called {folder} to {name}."));
        }
        let its = self.report.map(|r| r.libraries_of(self.app));
        let there = its.iter().flatten().find(|l| l.folder == folder);
        if let Some(there) = there {
            return match there.disk.as_deref() == disk {
                true => Ok(()),
                false => Err(format!(
                    "What people brought to {name} is {} on {computer}. It stays there: Daedalus cannot move it yet.",
                    there.place
                )),
            };
        }
        let Some(disk) = disk else { return Ok(()) };
        let Some(report) = self.report else {
            return Err(format!(
                "{computer} has not said yet which disks it has. Try again when it is on."
            ));
        };
        let Some(disks) = &report.disks else {
            return Err(format!("Update Daedalus on {computer} first: it cannot put an app’s files on another disk yet."));
        };
        let found = disks.iter().find(|d| d.id.as_deref() == Some(disk));
        let found = found.ok_or_else(|| {
            format!("That disk is not connected to {computer} now. Connect it and try again.")
        })?;
        match &found.why {
            Some(why) => Err(format!("{name} cannot use the disk {}. {why}", found.name)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn report(more: serde_json::Value) -> ContainersReport {
        let disk = |id: Option<&str>, name: &str, why: Option<&str>| {
            json!({
                "id": id, "name": name, "at": null, "free": 1, "size": 2,
                "room": "enough", "why": why,
            })
        };
        let mut r = json!(ContainersReport::default());
        r["disks"] = json!([
            disk(None, "Its own", None),
            disk(Some("ssd"), "Films", None),
            disk(Some("old"), "Old", Some("It is read only.")),
        ]);
        for (k, v) in more.as_object().unwrap() {
            r[k] = v.clone();
        }
        serde_json::from_value(r).unwrap()
    }

    fn there(disk: Option<&str>) -> serde_json::Value {
        json!({"libraries": [{
            "app": "photos", "name": "Photos", "folder": "library",
            "place": "in /mnt/films", "disk": disk, "away": false,
            "runs": false, "left": true, "free": 1, "room": "enough",
        }]})
    }

    fn pick(
        report: Option<&ContainersReport>,
        was: &[(&str, &str)],
        said: &[(&str, Option<&str>)],
    ) -> Result<Vec<(String, String)>, String> {
        let at = At {
            app: "photos",
            name: "Photos",
            brings: &["library".into()],
            computer: "mini",
            report,
        };
        let was = was.iter().map(|(f, d)| (f.to_string(), d.to_string()));
        let said = said.iter();
        let said = said.map(|(f, d)| (f.to_string(), d.map(String::from)));
        let all = at.pick(was.collect(), said.collect())?;
        Ok(all.into_iter().collect())
    }

    #[test]
    fn a_disk_is_picked_kept_and_taken_back() {
        let r = report(json!({}));
        let ssd = vec![("library".to_string(), "ssd".to_string())];
        let to = |disk| [("library", disk)];
        assert_eq!(pick(Some(&r), &[], &to(Some("ssd"))), Ok(ssd.clone()));
        // Not said again, it stays, also while that computer is away.
        assert_eq!(pick(None, &[("library", "ssd")], &[]), Ok(ssd.clone()));
        assert_eq!(pick(Some(&r), &[("library", "ssd")], &to(None)), Ok(vec![]));
        // Its own disk is no choice that has to wait for a computer.
        assert_eq!(pick(None, &[], &to(None)), Ok(vec![]));
        // A folder the app has no more.
        assert_eq!(pick(Some(&r), &[("films", "ssd")], &[]), Ok(vec![]));
        // It is there already, and is said again.
        let r = report(there(Some("ssd")));
        assert_eq!(pick(Some(&r), &[], &to(Some("ssd"))), Ok(ssd));
    }

    #[test]
    fn what_cannot_be_says_why() {
        let r = report(json!({}));
        let no = |report, folder, disk, says: &str| {
            let why = pick(report, &[], &[(folder, disk)]).unwrap_err();
            assert!(why.contains(says), "{why}");
        };
        let ssd = Some("ssd");
        no(Some(&r), "database", ssd, "People bring nothing called");
        no(Some(&r), "library", Some("gone"), "not connected to mini");
        no(
            Some(&r),
            "library",
            Some("old"),
            "disk Old. It is read only.",
        );
        no(None, "library", ssd, "mini has not said yet which disks");
        let older = report(json!({"disks": null}));
        no(
            Some(&older),
            "library",
            ssd,
            "Update Daedalus on mini first",
        );
        // What is there is never left behind for an empty folder.
        let elsewhere = report(there(Some("ssd")));
        let stays = "is in /mnt/films on mini. It stays there";
        no(Some(&elsewhere), "library", None, stays);
        let own = report(there(None));
        no(Some(&own), "library", ssd, stays);
    }
}
