//! A phone's line to its home: what it may do there, and until when. The home
//! is the real one, its store included, and the way is this computer's own.

use std::io::{Read, Write};

use daedalus_core::invitation::Purpose;
use daedalus_core::net::line::{Held, Line, No, Setup, Who};

use super::grants::{join, site, Site, OWNER};
use super::*;
use crate::controller::line::{HomeLine, Open, Place};
use crate::controller::rotation::Keys;
use crate::controller::visits::{self, Visits};
use crate::line::{talk, Told};
use daedalus_core::meeting::address::Address;

/// A home whose line is on. `music` is an app of its own.
struct Home {
    site: Site,
    _line: Open,
    dir: PathBuf,
    _app: crate::node::front::tests::TestApp,
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn home(name: &str) -> Option<Home> {
    let site = site(name, &[]).unwrap()?;
    let dir = scratch(&format!("{name}-line"));
    let sealed = crate::os::seal(&*site.ctl.id.seed()).unwrap();
    let key = dir.join(crate::identity::FILE);
    crate::util::write_atomic(&key, &sealed, crate::util::Access::Private).unwrap();
    // On since long ago: no meeting server is asked.
    let mut line = serde_json::to_value(crate::line::Kept::load(&crate::line::Files(
        dir.join("none"),
    )))
    .unwrap();
    line["on"] = true.into();
    std::fs::write(dir.join(crate::controller::line::FILE), line.to_string()).unwrap();
    let app = crate::node::front::tests::app("music of the home");
    let moved = vec![crate::core::config::MovedApp {
        id: "music".into(),
        name: "Music".into(),
        at: app.at,
    }];
    let line = HomeLine::open(Place {
        keys: Arc::new(Keys::load(&dir).unwrap()),
        registry: Arc::downgrade(&site.ctl.registry),
        relays: vec![],
        dir: dir.clone(),
        port: Some(0),
        visits: Arc::new(Visits::new(&dir, visits::moved(moved))),
    })
    .unwrap();
    Some(Home {
        site,
        _line: line,
        dir,
        _app: app,
    })
}

impl Home {
    fn told(&self, who: &Identity) -> Told {
        let registry = &self.site.ctl.registry;
        let key = who.public_key().to_bytes();
        let mut told = None;
        wait_for("the home's line", 10, || {
            told = registry
                .line()
                .and_then(|l| l.tell(&key, &Default::default()).ok());
            told.is_some()
        });
        told.unwrap()
    }
    fn call(&self, who: &Identity, as_a: Who) -> anyhow::Result<(Line, Held)> {
        let key = self.site.ctl.id.public_key().to_bytes();
        let note = Address::open(&self.told(who).address.unwrap(), &key)?;
        let line = Line::start(
            who,
            Setup {
                who: as_a,
                address_key: *Identity::generate().seed(),
                port: Some(0),
                relays: vec![],
                roots: vec![],
            },
        )?;
        let held = line.dial(&note, Duration::from_secs(10))?;
        Ok((line, held))
    }
}

const SOON: Duration = Duration::from_secs(5);

/// Whatever it says it is when it calls: the home knows whose key that is.
#[test]
fn a_phone_begins_a_link_and_visits_and_nothing_else() {
    let (phone, nobody) = (id(51), id(53));
    let Some(mut home) = home("phone-may") else {
        return;
    };
    let registry = home.site.ctl.registry.clone();
    let cfg = registry.grants.host.as_ref().unwrap();
    join(cfg, &mut home.site.db, &phone, Purpose::Device).unwrap();
    for as_a in [Who::Phone, Who::Computer] {
        let (_line, held) = home.call(&phone, as_a).unwrap();
        for what in ["ask", "apps", "sessions", "model", "run", "next"] {
            let no = held.open(what, SOON).err().unwrap();
            assert_eq!(no.no, Some(No::NotAllowed), "{what}: {no}");
        }
        let mut music = held.open(talk::VISIT, SOON).unwrap();
        music
            .write_all(b"GET / HTTP/1.1\r\nHost: music.localhost\r\n\r\n")
            .unwrap();
        let mut said = String::new();
        music.read_to_string(&mut said).unwrap();
        assert!(said.ends_with("music of the home"), "{said}");
    }
    assert!(home.call(&nobody, Who::Phone).is_err());
}

/// Lost, and removed on the home's page: its line ends, with what it has open
/// there, and it gets no other.
#[test]
fn a_removed_phones_line_is_cut() {
    let phone = id(54);
    let Some(mut home) = home("phone-cut") else {
        return;
    };
    let registry = home.site.ctl.registry.clone();
    let cfg = registry.grants.host.as_ref().unwrap();
    let grant = join(cfg, &mut home.site.db, &phone, Purpose::Device).unwrap();
    let (_line, held) = home.call(&phone, Who::Phone).unwrap();
    let mut open = held.open(talk::VISIT, SOON).unwrap();
    open.write_all(b"GET /events HTTP/1.1\r\nHost: music.localhost\r\n\r\n")
        .unwrap();
    open.read_exact(&mut [0; 100]).unwrap();
    cfg.session(&mut home.site.db)
        .revoke(&OWNER, &grant)
        .unwrap();
    let began = Instant::now();
    let _ = std::io::copy(&mut open, &mut std::io::sink());
    assert!(began.elapsed() < SOON);
    wait_for("its line cut", 5, || held.ended());
    assert!(home.call(&phone, Who::Phone).is_err());
}
