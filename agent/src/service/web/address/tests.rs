use std::path::PathBuf;
use std::sync::Mutex;

use daedalus_controller_core::operations::{all as actions, Access, Mode};

use super::*;
use crate::address::{Here, Said};
use crate::node::way_in::Report;
use crate::os::way_in::Wall;
use crate::util::LockExt;

const MINI: &str = "mini-id";

/// One computer, which answers what it is told to.
struct Home(Mutex<Result<Said, NoAnswer>>);

impl Reach for Home {
    fn computers(&self) -> Vec<String> {
        vec![MINI.into()]
    }
    fn name(&self, _: &str) -> Option<String> {
        Some("Mac mini".into())
    }
    fn ask(&self, _: &str, _: &Ask) -> Result<Said, NoAnswer> {
        self.0.lock_ok().clone()
    }
    fn lives(&self, _: &str) -> Result<Option<String>, String> {
        Ok(Some(MINI.into()))
    }
    fn put(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn stuck(&self, _: &str) -> Option<String> {
        None
    }
    fn outside(&self, _: &str) -> bool {
        false
    }
}

fn kept_in(text: &Value) -> (PathBuf, Arc<Addresses>) {
    let dir = std::env::temp_dir().join(crate::util::mint_id());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(kept::FILE), text.to_string()).unwrap();
    let all = Addresses::open(&dir, Ok("here".into()));
    (dir, all)
}

fn photos() -> BTreeMap<String, App> {
    let its = App {
        name: "Photos".into(),
        computer: MINI.into(),
        runs: true,
    };
    [("photos".to_string(), its)].into()
}

fn open() -> Value {
    json!({
        "version": 1, "at": "here",
        "computers": { MINI: {
            "whose": "0123456789abcdef", "tunnel": "t", "name": "Mac mini",
            "account": { "id": "a", "name": "Ana" },
            "left": { "old.example.com": { "app": "photos", "domain": "example.com" } },
        } },
        "apps": { "photos": {
            "computer": MINI, "name": "photos.example.com", "domain": "example.com", "is": "open",
        } },
    })
}

fn said(state: State) -> Said {
    Said {
        apps: vec![Here {
            app: "photos".into(),
            name: Some("photos.example.com".into()),
            open: true,
            last: Some(1_798_000_000),
            at_home: Some("http://mac-mini.local:8501".into()),
        }],
        way: Some(Report {
            state,
            said: "this network lets nothing out".into(),
            version: None,
            wall: Wall::Whole,
        }),
        ..Said::default()
    }
}

#[test]
fn an_app_s_line_has_its_address_its_last_visit_and_what_is_wrong() {
    let (_dir, all) = kept_in(&open());
    let home = Home(Mutex::new(Ok(said(State::Answering))));
    let read = |home: &Home| {
        all.look(home, MINI);
        let mut page = page(home, photos(), &all);
        (page.apps.remove(0), page)
    };
    let (app, whole) = read(&home);
    let its = app.address.unwrap();
    assert_eq!(its.address, "https://photos.example.com");
    assert!(its.open && !its.again && its.problem.is_none());
    assert_eq!(its.last, Some(1_798_000_000));
    assert_eq!(app.at_home.as_deref(), Some("http://mac-mini.local:8501"));
    assert_eq!((whole.header.as_str(), whole.broken), ("X-Door-Key", None));
    assert!(whole.in_clear.contains("https://"));
    let left = &whole.left[0];
    assert_eq!(
        (left.name.as_str(), left.account.as_str()),
        ("old.example.com", "Ana")
    );

    *home.0.lock_ok() = Ok(said(State::Blocked));
    let its = read(&home).0.address.unwrap();
    assert_eq!(
        its.problem.as_deref(),
        Some("This network lets nothing out.")
    );
    *home.0.lock_ok() = Ok(Said {
        needs_key: true,
        ..said(State::Connected)
    });
    let its = read(&home).0.address.unwrap();
    assert!(its.again && its.problem.unwrap().contains("lost the key of its tunnel"));
    *home.0.lock_ok() = Err(NoAnswer::Away);
    let (app, _) = read(&home);
    assert!(app.cannot.unwrap().contains("Mac mini cannot be reached"));
    assert!(app.address.unwrap().problem.is_some());
    *home.0.lock_ok() = Err(NoAnswer::Old);
    assert_eq!(
        read(&home).0.cannot.unwrap(),
        "Update Daedalus on Mac mini first."
    );
}

/// Without that, a page would say that nothing is open.
#[test]
fn rows_that_cannot_be_read_are_said() {
    let (_dir, all) = kept_in(&json!({ "version": 9 }));
    let page = page(&Home(Mutex::new(Err(NoAnswer::Away))), photos(), &all);
    assert!(page.broken.unwrap().contains("cannot be read"));
    assert!(!page.offered);
}

/// What opens the home to the internet is a person's, at a screen.
#[test]
fn no_assistant_and_nobody_but_an_owner_is_offered_any_of_it() {
    let its: Vec<_> = actions().filter(|a| a.id.starts_with("address.")).collect();
    assert_eq!(its.len(), 9);
    for a in its {
        assert!(a.ai.is_none() && a.phone.is_none(), "{}", a.id);
        assert_eq!(a.who, Access::Owner, "{}", a.id);
        assert!(a.kept.is_none(), "{}", a.id);
        // These two are no operations: their doors ask for a passkey again.
        assert!(!["address.show", "address.new_key"].contains(&a.id));
    }
    let key = actions().find(|a| a.id == "address.key").unwrap();
    assert!(key.secret && key.mode == Mode::Ask);
}
