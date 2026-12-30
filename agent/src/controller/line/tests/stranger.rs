//! Somebody with another key answers at the home's address: they open nothing here.

use super::*;
use crate::controller::line::Held;
use crate::node::front::tests::{app, in_a_home, installed};
use daedalus_core::meeting::address::Address;
use daedalus_core::net::home::Told;
use daedalus_core::net::line::Line;

/// The line answers at the home's address, but under a key this computer does not
/// trust (an old home's disk, after its key was rotated). It may hear the words
/// of the home's key, and it must open nothing here.
#[test]
fn another_key_at_the_homes_address_opens_no_app_here() {
    stranger(false);
}
/// Nor once the computer asked it for the words and went on: that line is over.
#[test]
fn another_keys_line_ends_once_it_was_asked() {
    stranger(true);
}
fn stranger(asked: bool) {
    let (home, thief, me) = (one(), one(), one());
    let dir = std::env::temp_dir().join(format!("stranger-{}-{asked}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let line = Line::start(
        &thief,
        Setup {
            who: Who::Computer,
            address_key: *one().seed(),
            port: Some(0),
            relays: vec![],
        },
    )
    .unwrap();
    let (tx, up) = std::sync::mpsc::channel::<Held>();
    line.answer(Arc::new(|_| Some(Who::Computer)), move |held| {
        drop(tx.send(held))
    })
    .unwrap();
    let mut way = line.way();
    let port = way.direct[0].rsplit_once(':').unwrap().1.to_string();
    way.direct = vec![format!("127.0.0.1:{port}")];
    let note = Address::sign(&home, 1, vec![way]).unwrap();

    let mut all = Shared::new(
        crate::core::role::Role::plain(),
        Default::default(),
        Default::default(),
        Default::default(),
        Shutdown::new(),
    );
    all.front = in_a_home(&all.link);
    let all = Arc::new(all);
    let photos = app("private photos");
    all.front.here(vec![installed("photos", &photos)]);
    crate::node::models::answer(&all, |asked| {
        asked.no(daedalus_core::net::line::No::Unknown, "")
    });
    let here = &all.link.line;
    here.open(
        Arc::new(Files(dir.join(crate::line::FILE))),
        me,
        Who::Computer,
    );
    let told = Told {
        address: Some(note),
        ..Default::default()
    };
    here.told(&home.public_key().to_bytes(), told);

    assert!(here.link(&pin(&home)).is_none(), "it is not the home");
    let held = up.recv_timeout(Duration::from_secs(10)).unwrap();
    if asked {
        let (link, _) = here.other().unwrap();
        drop(link);
        std::thread::sleep(Duration::from_secs(5));
    }
    let about = daedalus_core::net::line::About {
        to: Some("photos".into()),
        ..talk::VISIT.into()
    };
    let got = held.open(about, Duration::from_secs(3)).map(|mut to| {
        to.write_all(b"GET / HTTP/1.1\r\nHost: photos.localhost\r\n\r\n")
            .unwrap();
        let mut said = String::new();
        to.read_to_string(&mut said).unwrap();
        said
    });
    let _ = std::fs::remove_dir_all(&dir);
    assert!(got.is_err(), "a key nobody trusts read: {got:?}");
}
