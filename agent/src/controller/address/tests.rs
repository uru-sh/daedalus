//! A home with two computers and a pretend Cloudflare. Each rule of ../address.rs
//! has its test: a cut after every request, no internet, a copy of the home.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::*;
use crate::address::{Here, Leads};
use crate::controller::cloudflare::tests::pretend::{Pretend, KEY};
use crate::controller::cloudflare::Domain;
use crate::node::way_in::{Report, State};
use crate::os::way_in::Wall;

mod copies;
mod cuts;
mod refused;
mod signs;

/// An app on a pretend computer.
#[derive(Clone, Default)]
struct App {
    on: String,
    /// What its plan names.
    name: Option<String>,
    open: bool,
    key: Option<String>,
}

#[derive(Default)]
struct World {
    apps: BTreeMap<String, App>,
    /// The tunnel each computer runs.
    runs: BTreeMap<String, String>,
    away: BTreeSet<String>,
    /// Every question, short, in order.
    asked: Vec<String>,
    /// What the home's file said when the front was told to open.
    row_at_open: Option<Is>,
    outside: bool,
    keys: usize,
    /// The front cannot keep what it is told.
    full: bool,
    cannot: Option<String>,
    /// What the home says of an app does not arrive.
    deaf: bool,
}

struct Home {
    dir: PathBuf,
    all: Arc<Addresses>,
    world: Arc<Mutex<World>>,
    at: Pretend,
    /// The answers a computer gives to a tunnel's key are read here.
    keys: Mutex<Vec<String>>,
}

const MINI: &str = "mini-id";
const DESK: &str = "desk-id";

fn dir() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("addresses-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Photos and Notes on the mini, Books on the desk.
fn home() -> Home {
    let dir = dir();
    let app = |on: &str| App {
        on: on.into(),
        ..App::default()
    };
    let world = World {
        apps: [("photos", MINI), ("notes", MINI), ("books", DESK)]
            .map(|(id, on)| (id.to_string(), app(on)))
            .into(),
        outside: true,
        ..World::default()
    };
    Home {
        all: Addresses::open(&dir, Ok("this".into())),
        world: Arc::new(Mutex::new(world)),
        at: Pretend::new(),
        keys: Mutex::default(),
        dir,
    }
}

impl Home {
    fn world(&self) -> std::sync::MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    /// As after the sign-in.
    fn signs_in(&self) {
        let domains = self.at.state.lock().unwrap().zones.clone();
        let text = |v: &Value| v.as_str().unwrap().to_string();
        let domains = domains.iter().map(|z| Domain {
            name: text(&z["name"]),
            id: text(&z["id"]),
            account: text(&z["account"]["id"]),
            account_name: text(&z["account"]["name"]),
            answers: true,
        });
        let domains = domains.collect();
        self.all
            .sign
            .give_back(self.at.cloudflare(), Allowed { domains });
    }

    fn show(&self, app: &str) -> Job {
        let on = self.world().apps[app].on.clone();
        self.show_as(app, &on, app)
    }

    fn show_as(&self, app: &str, computer: &str, label: &str) -> Job {
        let show = Show {
            app: app.into(),
            computer: computer.into(),
            label: label.into(),
            domain: "example.com".into(),
        };
        self.signs_in();
        let run = self.all.show(&show).unwrap();
        run(&self.all, self);
        self.all.job().unwrap()
    }

    fn sweep(&self, computer: &str) -> Job {
        self.signs_in();
        let run = self.all.sweep(computer).unwrap();
        run(&self.all, self);
        self.all.job().unwrap()
    }

    fn look(&self) {
        for computer in [MINI, DESK] {
            self.all.look(self, computer);
        }
    }

    /// The home starts again, on `here`.
    fn starts_again(&mut self, here: &str) {
        self.all = Addresses::open(&self.dir, Ok(here.into()));
    }

    fn open(&self) -> Vec<String> {
        let world = self.world();
        let open = world.apps.iter().filter(|(_, a)| a.open);
        open.map(|(id, _)| id.clone()).collect()
    }

    fn file(&self) -> String {
        std::fs::read_to_string(self.dir.join(FILE)).unwrap_or_default()
    }

    fn rows(&self) -> BTreeMap<String, Row> {
        self.all.all().unwrap().0
    }
}

impl Reach for Home {
    fn computers(&self) -> Vec<String> {
        vec![MINI.into(), DESK.into()]
    }
    fn name(&self, computer: &str) -> Option<String> {
        let name = computer.strip_suffix("-id")?;
        Some(name.into())
    }
    fn ask(&self, computer: &str, ask: &Ask) -> Result<Said, NoAnswer> {
        let row = match ask {
            Ask::Open { app } => self.rows().get(app).map(|r| r.is),
            _ => None,
        };
        let mut w = self.world();
        if w.away.contains(computer) {
            return Err(NoAnswer::Away);
        }
        w.row_at_open = row.or(w.row_at_open);
        let mut said = Said::default();
        let words = match ask {
            Ask::Look => "look".into(),
            Ask::Open { app } => {
                w.keys += 1;
                let new = format!("door-key-{}", w.keys);
                let a = w.apps.get_mut(app).unwrap();
                match &a.name {
                    Some(_) => {
                        a.open = true;
                        said.key = Some(a.key.get_or_insert(new).clone());
                    }
                    None => said.no = Some("it has no name".into()),
                }
                format!("open {app}")
            }
            Ask::Close { app } => {
                w.apps.get_mut(app).unwrap().open = false;
                if w.full {
                    said.no = Some("it is closed, but that could not be kept yet".into());
                }
                format!("close {app}")
            }
            Ask::Key { app } => {
                said.key.clone_from(&w.apps[app].key);
                "key".into()
            }
            Ask::NewKey { .. } => "new key".into(),
            Ask::Keep { tunnel, key } => {
                w.runs.insert(computer.into(), tunnel.clone());
                self.keys.lock().unwrap().push(key.clone());
                "keep".into()
            }
            Ask::Gone => {
                w.runs.remove(computer);
                "gone".into()
            }
            Ask::Agree { leads } => {
                let runs = w.runs.get(computer);
                match leads {
                    Leads::None => {
                        w.runs.remove(computer);
                        "agree none".into()
                    }
                    Leads::By(t) => {
                        said.needs_key = runs != Some(t);
                        "agree".into()
                    }
                }
            }
            Ask::Opened { well } => format!("opened {well}"),
        };
        w.asked.push(format!("{computer} {words}"));
        let its = w.apps.iter().filter(|(_, a)| a.on == computer);
        let its = its.filter(|(_, a)| a.name.is_some() || a.key.is_some());
        said.apps = its
            .map(|(id, a)| Here {
                app: id.clone(),
                name: a.name.clone(),
                open: a.open,
                ..Here::default()
            })
            .collect();
        said.cannot.clone_from(&w.cannot);
        said.way = w.runs.contains_key(computer).then(|| Report {
            state: State::Connected,
            said: String::new(),
            version: None,
            wall: Wall::Whole,
        });
        Ok(said)
    }
    fn lives(&self, app: &str) -> Result<Option<String>, String> {
        Ok(self.world().apps.get(app).map(|a| a.on.clone()))
    }
    fn put(&self, app: &str) -> Result<(), String> {
        if self.world().deaf {
            return Ok(());
        }
        let Some(on) = self.lives(app)? else {
            return Ok(());
        };
        let named = self.all.of(app, &on).map(|o| o.name);
        let mut w = self.world();
        let a = w.apps.get_mut(app).unwrap();
        // As the front does: another name, or none, and its key is gone.
        if a.name != named {
            (a.open, a.key) = (false, None);
        }
        a.name = named;
        Ok(())
    }
    fn stuck(&self, _: &str) -> Option<String> {
        None
    }
    fn outside(&self, _: &str) -> bool {
        self.world().outside
    }
}

fn good(job: &Job) {
    assert!(
        job.over && job.error.is_none() && job.copy.is_none(),
        "{job:?}"
    );
}

#[test]
fn an_app_gets_its_address_in_this_order() {
    let h = home();
    good(&h.show("photos"));
    assert_eq!(h.open(), ["photos"]);
    let (names, tunnels) = h.at.stands();
    assert_eq!(
        (names, tunnels.len()),
        (vec!["photos.example.com".to_string()], 1)
    );
    // Written down as open before the front was told.
    assert_eq!(h.world().row_at_open, Some(Is::Open));
    let asked = h.world().asked.clone();
    let at = |what: &str| {
        asked
            .iter()
            .position(|a| a == &format!("{MINI} {what}"))
            .unwrap()
    };
    assert!(at("keep") < at("open photos") && at("open photos") < at("opened true"));
    // A second one goes by the same tunnel, and the first stays.
    good(&h.show("notes"));
    let (names, tunnels) = h.at.stands();
    assert_eq!((names.len(), tunnels.len()), (2, 1));
    // And another computer has its own.
    good(&h.show("books"));
    assert_eq!(h.at.stands().1.len(), 2);
    h.look();
    assert_eq!(h.open(), ["books", "notes", "photos"]);
}

#[test]
fn what_it_keeps_and_says_has_no_key_in_it() {
    let h = home();
    let job = format!("{:?}", h.show("photos"));
    h.look();
    let keys = h.keys.lock().unwrap().clone();
    let door = h.world().apps["photos"].key.clone().unwrap();
    assert!(keys.len() == 1 && door.starts_with("door-key"));
    let mut said = vec![h.file(), job];
    // Also where Cloudflare itself says it back.
    h.at.state.lock().unwrap().only = Some((
        400,
        serde_json::json!({"errors": [{"message": format!("no {KEY}")}]}),
    ));
    said.push(format!("{:?}", h.show("notes")));
    said.push(format!("{:?}", h.all.close(&h, "photos")));
    for text in said {
        for key in [&keys[0], &door, &KEY.to_string()] {
            assert!(!text.contains(key.as_str()), "{text}");
        }
    }
}

#[test]
fn a_name_of_somebody_else_is_said_before_anything_is_begun() {
    let h = home();
    let theirs = h.at.record('b', "A", "photos.example.com", "192.0.2.1", "");
    let job = h.show("photos");
    assert!(job.taken);
    assert_eq!(
        job.error.as_deref(),
        Some("photos.example.com is used by something else. Choose another name.")
    );
    assert!(h.rows().is_empty() && h.at.state.lock().unwrap().writes.is_empty());
    // The sign-in is still good for another name.
    assert!(matches!(h.all.sign.stands().0, SignedIn::In(_)));
    good(&h.show_as("photos", MINI, "pictures"));
    // Theirs survives all of it: a new name, the close and the removal.
    good(&h.show_as("photos", MINI, "album"));
    assert_eq!(h.at.stands().0, ["album.example.com"]);
    h.all.close(&h, "photos").unwrap();
    good(&h.sweep(MINI));
    assert_eq!(h.at.stands(), (vec![], vec![]));
    assert!(h.at.has(&theirs));
}

#[test]
fn closed_without_the_internet_and_the_name_goes_later() {
    let h = home();
    good(&h.show("photos"));
    h.at.state.lock().unwrap().cut = Some((0, false));
    let asked = h.at.state.lock().unwrap().asked;
    h.world().asked.clear();
    assert_eq!(h.all.close(&h, "photos").unwrap(), None);
    assert!(h.open().is_empty());
    h.look();
    // The front, then the tunnel; Cloudflare was not asked.
    let did = h.world().asked.clone();
    let at = |what: &str| did.iter().position(|a| a == &format!("{MINI} {what}"));
    assert_eq!(at("close photos"), Some(0));
    assert!(at("agree none").is_some() && h.world().runs.is_empty());
    assert_eq!(h.at.state.lock().unwrap().asked, asked);
    let (_, ways) = h.all.all().unwrap();
    assert!(ways[MINI].left.contains_key("photos.example.com"));
    // Opened again before that, with the key that the phones have.
    let key = h.world().apps["photos"].key.clone();
    h.at.state.lock().unwrap().cut = None;
    good(&h.show("photos"));
    assert!(key.is_some() && h.world().apps["photos"].key == key);
    // Removed: nothing is left, and its plan names nothing.
    h.all.close(&h, "photos").unwrap();
    good(&h.sweep(MINI));
    assert_eq!(h.at.stands(), (vec![], vec![]));
    assert!(h.all.all().unwrap().1.is_empty());
    assert_eq!(h.world().apps["photos"].name, None);
}

#[test]
fn a_computer_that_is_away_is_closed_when_it_is_back() {
    let h = home();
    good(&h.show("photos"));
    h.world().away.insert(MINI.into());
    let said = h.all.close(&h, "photos").unwrap().unwrap();
    assert!(said.contains("as soon as it is back"), "{said}");
    h.look();
    assert_eq!(h.open(), ["photos"]);
    h.world().away.clear();
    h.look();
    assert!(h.open().is_empty());
}

#[test]
fn what_could_not_be_kept_closed_is_said() {
    let h = home();
    good(&h.show("photos"));
    h.world().full = true;
    let said = h.all.close(&h, "photos").unwrap().unwrap();
    assert_eq!(said, "It is closed, but that could not be kept yet.");
}

#[test]
fn an_app_that_leaves_takes_no_address_along() {
    let h = home();
    good(&h.show("photos"));
    h.world().apps.get_mut("photos").unwrap().on = DESK.into();
    assert_eq!(h.all.of("photos", DESK), None);
    h.look();
    assert!(h.rows().is_empty() && h.world().runs.is_empty());
    assert!(h.open().is_empty());
}

#[test]
fn where_it_cannot_be_it_says_why_and_begins_nothing() {
    let h = home();
    h.world().cannot = Some("the wall was not tried here yet".into());
    let job = h.show("photos");
    assert_eq!(
        job.error.as_deref(),
        Some("The wall was not tried here yet.")
    );
    assert!(h.rows().is_empty() && h.at.stands().1.is_empty());
}

#[test]
fn a_new_line_to_cloudflare_is_tried_from_outside() {
    let h = home();
    h.world().outside = false;
    let job = h.show("photos");
    assert!(job
        .error
        .unwrap()
        .contains("did not answer from outside yet"));
    // It is open all the same, and tried again.
    assert_eq!(h.rows()["photos"].is, Is::Open);
    h.world().outside = true;
    h.look();
    let tried = format!("{MINI} opened true");
    assert!(h.world().asked.contains(&tried));
}
