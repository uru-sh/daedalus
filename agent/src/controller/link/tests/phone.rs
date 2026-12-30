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
use crate::link::Way;
use daedalus_core::link::light::{Cadence as LightCadence, Light};
use daedalus_core::meeting::address::Address;
use daedalus_core::net::home::Memory;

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
        for what in [
            talk::ASK,
            talk::APPS,
            talk::SESSIONS,
            talk::MODEL,
            talk::RUN,
            "next",
        ] {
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

/// The phone's own part (ios/core), as it runs in the app.
struct Phone {
    light: Arc<Light>,
    kept: Arc<Memory>,
    stop: Shutdown,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Phone {
    /// It knows the home's `address`, and what it `kept` of the line.
    fn starts(home: &Home, id: &Identity, address: &str, kept: &str) -> Self {
        let kept = Arc::new(Memory::new(kept));
        let light = Light::new(
            id,
            crate::net::Dialer::Direct,
            address.into(),
            pin_of(&home.site.ctl.id),
            phone_hello(),
            kept.clone(),
        );
        let light = light.unwrap().with_cadence(LightCadence {
            backoff_min: Duration::from_millis(100),
            backoff_max: Duration::from_millis(400),
            ..LightCadence::default()
        });
        let stop = Shutdown::new();
        let (runs, until) = (light.clone(), stop.clone());
        let thread = std::thread::spawn(move || runs.run(&until));
        Self {
            light,
            kept,
            stop,
            thread: Some(thread),
        }
    }
    fn way(&self) -> Option<Way> {
        self.light.status().way
    }
    fn opens(&self, app: &str) -> Result<String, String> {
        let mut to = self.light.visit()?;
        let ask = format!("GET / HTTP/1.1\r\nHost: {app}.localhost\r\n\r\n");
        to.write_all(ask.as_bytes()).map_err(|e| e.to_string())?;
        let mut said = String::new();
        to.read_to_string(&mut said).map_err(|e| e.to_string())?;
        Ok(said)
    }
    /// What it kept, for the next start.
    fn ends(mut self) -> String {
        self.stop.stop();
        let began = Instant::now();
        self.thread.take().unwrap().join().unwrap();
        // The app has a few seconds when it goes to the background.
        assert!(began.elapsed() < Duration::from_secs(3));
        self.kept.text()
    }
}

/// Nobody is there: the home's address, for a phone that is away.
const AWAY: &str = "127.0.0.1:1";

#[test]
fn a_phone_at_home_learns_the_line_and_away_it_is_the_way() {
    let phone = id(55);
    let Some(mut home) = home("phone-away") else {
        return;
    };
    let registry = home.site.ctl.registry.clone();
    let cfg = registry.grants.host.as_ref().unwrap();
    let grant = join(cfg, &mut home.site.db, &phone, Purpose::Device).unwrap();
    home.told(&phone);

    // On the home's network it comes by the address, and moves over.
    let address = home.site.ctl.listener.local_addr.to_string();
    let here = Phone::starts(&home, &phone, &address, "");
    wait_for("the line", 15, || here.way() == Some(Way::Direct));
    assert!(here.opens("music").unwrap().ends_with("music of the home"));
    here.light.report(&phone_telemetry()).unwrap();
    wait_for("its report", 5, || !registry.phones().unwrap().is_empty());
    let kept = here.ends();
    wait_for("it left", 5, || {
        registry.get(&phone.node_id(), true).is_err()
    });

    // Without having been there it has no way.
    let lost = Phone::starts(&home, &phone, AWAY, "");
    std::thread::sleep(Duration::from_secs(2));
    assert!(!lost.light.status().connected && lost.opens("music").is_err());
    lost.ends();

    // Away. It is there again within a moment, and says so.
    let began = Instant::now();
    let away = Phone::starts(&home, &phone, AWAY, &kept);
    wait_for("the home", 10, || away.way() == Some(Way::Direct));
    println!("away: linked after {:?}", began.elapsed());
    assert!(began.elapsed() < Duration::from_secs(3));
    assert!(away.opens("music").unwrap().ends_with("music of the home"));
    assert!(away.opens("films").unwrap().contains("no app called films"));
    away.light
        .report(&serde_json::json!({"sampled_at": "t"}))
        .unwrap();

    // Removed meanwhile: the line is cut, and no new one is let in.
    cfg.session(&mut home.site.db)
        .revoke(&OWNER, &grant)
        .unwrap();
    wait_for("the cut", 5, || !away.light.status().connected);
    std::thread::sleep(Duration::from_secs(3));
    assert!(!away.light.status().connected && away.light.status().way.is_none());
    assert!(away.opens("music").is_err());
    away.ends();
}

/// It unpairs from wherever it is, and the home hears it.
#[test]
fn a_phone_leaves_over_the_line() {
    let phone = id(56);
    let Some(mut home) = home("phone-leaves") else {
        return;
    };
    let registry = home.site.ctl.registry.clone();
    let cfg = registry.grants.host.as_ref().unwrap();
    join(cfg, &mut home.site.db, &phone, Purpose::Device).unwrap();
    home.told(&phone);
    let address = home.site.ctl.listener.local_addr.to_string();
    let here = Phone::starts(&home, &phone, &address, "");
    wait_for("the line", 15, || here.way() == Some(Way::Direct));
    let kept = here.ends();
    let away = Phone::starts(&home, &phone, AWAY, &kept);
    wait_for("the home", 10, || away.way() == Some(Way::Direct));
    away.light.leave(Duration::from_secs(5)).unwrap();
    away.ends();
    assert!(home.call(&phone, Who::Phone).is_err());
}

/// A computer has asked for the note since before there were phones on a line.
#[test]
fn a_computer_is_not_told_that_phones_may_ask() {
    let (ctl, computer) = (controller(fast()), id(57));
    approve(&ctl.registry, &computer, Default::default());
    let (_tls, said) = raw(&ctl, &computer).unwrap();
    assert!(!said.contains("phone_line"), "{said}");
}
