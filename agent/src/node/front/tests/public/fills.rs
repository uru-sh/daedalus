//! The tenth of ../public.rs again: what one visitor, one app and one account may
//! take, and for how long.

use super::stays::{going_on, wait};
use super::*;
use crate::node::front::places::{FORMS, FORMS_EACH, GUESTS, GUESTS_EACH, KNOCKING, SENDING};

/// The same from another place of the internet.
fn from_ip(n: usize, name: &str, first: &str, more: &str) -> String {
    let ip = format!("198.51.{}.{}", n / 250, n % 250 + 1);
    from(name, first, more).replace("203.0.113.7", &ip)
}

fn sends(o: &Open, text: &str) -> TcpStream {
    let mut to = knock_as(&o.front, Some(TUNNEL));
    to.write_all(text.as_bytes()).unwrap();
    to
}

/// How long it goes on, sending a byte now and then.
fn trickles(mut to: TcpStream, most: Duration) -> Duration {
    let at = Instant::now();
    to.set_nonblocking(true).unwrap();
    let mut said = [0; 4096];
    while at.elapsed() < most {
        match to.read(&mut said) {
            Ok(0) => break,
            Err(e) if e.kind() != io::ErrorKind::WouldBlock => break,
            _ => {}
        }
        if to.write_all(b"a").is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    at.elapsed()
}

#[test]
fn another_account_takes_no_place() {
    let o = open();
    let silent: Vec<_> = (0..KNOCKING * 2)
        .map(|_| knock_as(&o.front, Some(Peer::Uid(4242))))
        .collect();
    // Each is let go at once, without a word.
    for mut to in silent {
        to.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        assert!(matches!(to.read(&mut [0; 9]), Ok(0)), "it is held");
    }
    o.takes("the tunnel's", &o.get("/", ""));
}

#[test]
fn a_head_and_a_form_have_their_time() {
    let o = open();
    let most = Duration::from_secs(16);
    let head = sends(&o, "GET / HTTP/1.1\r\nA: ");
    let form = |more: &str| sends(&o, &from(NAME, "POST /.door", more));
    let form_slow = form("Content-Length: 900\r\n");
    let silent = [sends(&o, "GET / HT"), form("Content-Length: 900\r\n")];
    let at = Instant::now();
    let slow = [head, form_slow].map(|to| std::thread::spawn(move || trickles(to, most)));
    for to in slow {
        let took = to.join().unwrap();
        assert!(
            (HEAD.mul_f32(0.8)..HEAD.mul_f32(1.3)).contains(&took),
            "{took:?}"
        );
    }
    for mut to in silent {
        to.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let _ = to.read_to_end(&mut Vec::new());
    }
    assert!(at.elapsed() < HEAD.mul_f32(1.4), "{:?}", at.elapsed());
    wait("forms", 0, || o.front.places.forms.lock_ok().len());
}

/// Half a form each, to `name`, from these addresses.
fn half_forms(o: &Open, name: &str, from_: impl Iterator<Item = String>) -> Vec<TcpStream> {
    let text = from(name, "POST /.door", "Content-Length: 900\r\n");
    from_
        .map(|ip| sends(o, &text.replace("203.0.113.7", &ip)))
        .collect()
}

fn forms(o: &Open) -> usize {
    o.front.places.forms.lock_ok().values().sum()
}

/// From one place, to any name: also one with more addresses of IPv6 than there
/// are places.
#[test]
fn slow_forms_of_one_place_do_not_keep_the_owner_out() {
    let o = open();
    let one = |n: usize| ["198.51.100.1".into(), format!("2001:db8:0:{n:x}::1")];
    let mut held = vec![];
    for (which, name) in [NAME, "nobody.example.org"].iter().enumerate() {
        let from_ = (0..FORMS * 2).map(|n| one(n)[which].clone());
        held.push(half_forms(&o, name, from_));
    }
    wait("forms", FORMS_EACH * 2, || forms(&o));
    assert_eq!(o.types(&o.key, "").number, 303);
}

/// All places are taken, by forms to one name: then no other is answered in
/// another way, or it is known which are open.
#[test]
fn full_places_say_nothing_of_the_name() {
    for filled in ["nobody.example.org", NAME] {
        let o = open();
        let from_ = (0..FORMS).map(|n| format!("198.51.100.{}", n / FORMS_EACH));
        let held = half_forms(&o, filled, from_);
        wait("forms", FORMS, || forms(&o));
        for name in [NAME, "notes.example.org", "nobody.example.org"] {
            let half = from(name, "POST /.door", "Content-Length: 900\r\n");
            o.refuses(name, &read(sends(&o, &half)));
        }
        o.takes("with the key", &o.get("/", ""));
        drop(held);
    }
}

/// Its size said before, and small: no parts, which have no end.
#[test]
fn a_form_comes_whole_or_not_at_all() {
    let o = open();
    let form = format!("key={}", o.key);
    let parts = from(NAME, "POST /.door", "Transfer-Encoding: chunked\r\n");
    let parts = format!("{parts}{:x}\r\n{form}\r\n0\r\n\r\n", form.len());
    o.refuses("in parts", &o.send(&parts));
    let sized = |form: &str| {
        let size = format!("Content-Length: {}\r\n", form.len());
        o.send(&(from(NAME, "POST /.door", &size) + form))
    };
    assert_eq!(sized(&form).number, 303);
    let long = |n: usize| format!("a={}&{form}", "x".repeat(n - form.len() - 3));
    assert_eq!(sized(&long(1024)).number, 303);
    o.refuses("too long", &sized(&long(1025)));
}

/// Whether a name is open is not to be seen from how a form to it is taken.
#[test]
fn a_form_says_nothing_of_the_name() {
    let o = open();
    for name in [NAME, "notes.example.org", "nobody.example.org"] {
        let mut to = sends(&o, &from(name, "POST /.door", "Content-Length: 5\r\n"));
        to.set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        assert!(
            to.read(&mut [0; 9]).is_err(),
            "{name}: answered before it was read"
        );
        to.write_all(b"key=x").unwrap();
        to.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        o.refuses(name, &read(to));
    }
}

/// Refused, and their upload is still coming.
#[test]
fn a_few_refused_ones_at_once_are_heard_out() {
    let o = open();
    let upload = from("nobody.example.org", "POST /", "Content-Length: 99999\r\n");
    let sending = &o.front.places.sending;
    // Whether one that is refused is still listened to when it has its page. Each
    // is for a fifth of a second, so of ten one is seen.
    let heard_out = || {
        (0..10).any(|_| {
            let before = sending.load(Ordering::Acquire);
            let mut to = sends(&o, &upload);
            let mut page = String::new();
            let _ = to.read_to_string(&mut page);
            assert!(page.contains(CLOSED));
            // Twice: one without a place is counted for no longer than it is asked.
            (0..2).all(|_| {
                std::thread::sleep(Duration::from_millis(20));
                sending.load(Ordering::Acquire) > before
            })
        })
    };
    assert!(heard_out());
    wait("sending", 0, || sending.load(Ordering::Acquire));
    let all: Vec<_> = (0..SENDING)
        .map(|_| Slot::take(sending, SENDING).unwrap())
        .collect();
    assert!(!heard_out());
    drop(all);
    assert!(heard_out());
}

#[test]
fn a_head_with_our_cookie_twice_has_none() {
    let o = open();
    let cookie = o.cookie();
    for no in [
        format!("Cookie: {cookie}; {cookie}\r\n"),
        format!("Cookie: {cookie}\r\nCookie: {cookie}\r\n"),
        format!("Cookie: {COOKIE}=9999999999.a; {cookie}\r\n"),
        format!("Cookie: {cookie}; a={}\r\n", "x".repeat(16 << 10)),
    ] {
        o.refuses(&no, &o.send(&from(NAME, "GET /", &no)));
        // The key does not go by cookies.
        o.takes("the key", &o.get("/", &no));
    }
}

#[test]
fn a_visit_that_is_over_leaves_nothing_behind() {
    let o = open();
    let guests = || o.front.now.lock_ok().guests.len();
    o.takes("one", &o.get("/", ""));
    assert_eq!(o.types(&o.key, "").number, 303);
    wait("guests", 0, guests);
    let visits = going_on(&o);
    assert_eq!(guests(), 2);
    drop(visits);
    wait("guests", 0, guests);
}

#[test]
fn one_app_s_guests_leave_room_for_another_s_and_all_have_an_end() {
    let o = open();
    let mut apps = vec![keyed("photos", &o.photos), keyed("notes", &o.notes)];
    let files = app("files");
    apps.push(keyed("files", &files));
    o.front.here(apps);
    let streams = |name: &str, key: &str, n: usize| -> Vec<_> {
        let name = format!("{name}.example.org");
        let text = from(&name, "GET /events", &format!("X-Door-Key: {key}\r\n"));
        (0..n).map(|_| sends(&o, &text)).collect()
    };
    let guests = || o.front.now.lock_ok().guests.len();
    let get = |name: &str, key: &str| {
        let name = format!("{name}.example.org");
        o.send(&from(&name, "GET /", &format!("X-Door-Key: {key}\r\n")))
            .number
    };
    let _photos = streams("photos", &o.key, GUESTS_EACH);
    wait("guests", GUESTS_EACH, guests);
    assert_eq!(get("photos", &o.key), 503);
    // The app hears of each a moment after it is counted.
    (0..GUESTS_EACH).for_each(|_| drop(o.photos.asked.recv().unwrap()));
    // Whoever has no key does not learn that it is full, and the key is typed.
    o.refuses("no key", &o.send(&from(NAME, "GET /", "")));
    assert_eq!(o.types(&o.key, "").number, 303);
    let notes = o.front.open_address("notes").unwrap();
    assert_eq!(get("notes", &notes), 200);
    wait("guests", GUESTS_EACH, guests);
    let _notes = streams("notes", &notes, GUESTS - GUESTS_EACH);
    wait("guests", GUESTS, guests);
    let files = o.front.open_address("files").unwrap();
    assert_eq!(get("files", &files), 503);
    // And at home nothing is noticed.
    let (_doors, port) = listening_in(&o.front, &o.dir);
    assert_eq!(super::get(port, "files", "/", "").number, 200);
}
