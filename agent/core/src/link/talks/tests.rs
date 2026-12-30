//! A link between two ends on this computer.

use super::*;
use crate::ipc::rpc::{ApiError, ErrorCode, Incoming, Request, Response};
use crate::net::line::{
    tests::{side, Side, NEW},
    Talks as Heard,
};

/// The two ends of one line: the computer's, and the home's with what comes.
struct Two {
    _sides: [Side; 2],
    computer: Held,
    home: Held,
    /// What the computer says.
    at_home: Heard,
    /// What the home says.
    here: Heard,
    links: Links,
    home_links: Links,
}
fn two() -> Two {
    let (a, b) = (side(NEW), side(NEW).answering());
    let computer = a.call(&b).unwrap();
    let home = b.heard().unwrap();
    Two {
        at_home: home.talks().unwrap(),
        here: computer.talks().unwrap(),
        _sides: [a, b],
        computer,
        home,
        links: Links::default(),
        home_links: Links::default(),
    }
}
impl Two {
    /// A link whose hello was said and answered.
    fn up(&self) -> (Talks, Talks) {
        let mut computer = self.links.begin(&self.computer);
        computer
            .send(&wire::request(1, "hello", &"it is me"))
            .unwrap();
        let mut home = self.next().unwrap();
        let Request { id, m, p } = request(&mut home);
        assert_eq!((m.as_str(), p.as_str()), ("hello", Some("it is me")));
        home.send(&ok(id)).unwrap();
        assert_eq!(answer(&mut computer), (1, true));
        (computer, home)
    }
    /// The home takes what comes next; a link, where that begins one.
    fn next(&self) -> Option<Talks> {
        self.home_links.take(self.at_home.recv().unwrap(), true)
    }
    fn all_to_the_computer(&self) {
        while let Ok(asked) = self.here.recv_timeout(Duration::from_millis(300)) {
            assert!(self.links.take(asked, false).is_none());
        }
    }
}

fn ok(id: u64) -> String {
    serde_json::to_string(&Response::ok(id, &"yes")).unwrap()
}
fn line(from: &mut Talks) -> Option<Incoming> {
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        match from.recv().unwrap() {
            Recv::Line(line) => return Some(Incoming::parse(&line).unwrap()),
            Recv::Idle => {}
            Recv::Closed => return None,
        }
    }
    panic!("nothing came")
}
fn request(from: &mut Talks) -> Request {
    match line(from) {
        Some(Incoming::Request(asked)) => asked,
        other => panic!("{other:?}"),
    }
}
fn event(from: &mut Talks) -> String {
    match line(from) {
        Some(Incoming::Event { e, .. }) => e,
        other => panic!("{other:?}"),
    }
}
fn answer(from: &mut Talks) -> (u64, bool) {
    match line(from) {
        Some(Incoming::Answer { id, result }) => (id.unwrap(), result.is_ok()),
        other => panic!("{other:?}"),
    }
}
/// Says a message by hand, and what became of it.
fn say(held: &Held, to: &str, body: &str) -> mpsc::Receiver<Result<Vec<u8>, NoTalk>> {
    let (tx, rx) = mpsc::channel();
    let about = About {
        to: Some(to.into()),
        ..LINK.into()
    };
    let within = Duration::from_secs(2);
    let heard = move |answer| drop(tx.send(answer));
    held.tell(&about, body.as_bytes(), 1 << 20, within, heard)
        .unwrap();
    rx
}
fn no(answer: &mpsc::Receiver<Result<Vec<u8>, NoTalk>>) -> No {
    let answer = answer.recv_timeout(Duration::from_secs(3)).unwrap();
    answer.unwrap_err().no.unwrap()
}

#[test]
fn both_say_and_ask_and_each_answer_finds_its_request() {
    let two = two();
    let (mut computer, mut home) = two.up();
    // Two requests, answered the other way round, one with an error.
    computer.send(&wire::request(7, "line", &())).unwrap();
    assert!(two.next().is_none());
    computer.send(&wire::request(9, "who", &())).unwrap();
    assert!(two.next().is_none());
    let (first, second) = (request(&mut home), request(&mut home));
    assert_eq!((first.m.as_str(), second.m.as_str()), ("line", "who"));
    home.send(&ok(second.id)).unwrap();
    assert_eq!(answer(&mut computer), (9, true));
    let refused = Response::err(Some(first.id), ApiError::new(ErrorCode::Busy, "later"));
    home.send(&serde_json::to_string(&refused).unwrap())
        .unwrap();
    assert_eq!(answer(&mut computer), (7, false));
    // The home asks, under a number the computer used too.
    home.send(&wire::request(7, "command", &())).unwrap();
    two.all_to_the_computer();
    let asked = request(&mut computer);
    computer.send(&ok(asked.id)).unwrap();
    assert_eq!(answer(&mut home), (7, true));
    // As large as a message may be, and no larger. It goes out while it is read.
    let large = "x".repeat(MAX_LINE - 40);
    let says = |mut computer: Talks| {
        let large = wire::event("telemetry", &large);
        std::thread::spawn(move || (computer.send(&large).is_ok(), computer))
    };
    let said = says(computer);
    assert!(two.next().is_none());
    assert_eq!(event(&mut home), "telemetry");
    let (true, mut computer) = said.join().unwrap() else {
        panic!("not said")
    };
    assert!(computer.send(&"x".repeat(MAX_LINE + 1)).is_err());
    home.set_max_line(100);
    let said = says(computer);
    assert!(two.next().is_none());
    assert!(home.recv().is_err());
    drop(home);
    let _ = said.join();
}

#[test]
fn messages_are_read_in_the_order_they_were_said() {
    let two = two();
    let (computer, mut home) = two.up();
    let to = |n: u64| format!("{}/{n}", computer.link);
    // The computer's next one is 1. They come backwards.
    for n in (1..=5).rev() {
        say(&two.computer, &to(n), &format!(r#"{{"e":"n{n}"}}"#));
        assert!(two.next().is_none());
    }
    for n in 1..=5 {
        assert_eq!(event(&mut home), format!("n{n}"));
    }
    // What is no message is skipped; an answer nobody asked for is none.
    say(&two.computer, &to(6), r#"{"id":1,"ok":"forged"}"#);
    say(&two.computer, &to(7), r#"{"e":"after"}"#);
    for _ in 0..2 {
        assert!(two.next().is_none());
    }
    assert_eq!(event(&mut home), "after");
    // One number twice is no order at all.
    say(&two.computer, &to(3), r#"{"e":"again"}"#);
    assert!(two.next().is_none());
    assert!(home.recv().is_err());
}

#[test]
fn what_a_home_says_before_its_welcome_is_there_waits_for_it() {
    let two = two();
    let mut computer = two.links.begin(&two.computer);
    computer.send(&wire::request(1, "hello", &())).unwrap();
    let mut home = two.next().unwrap();
    let hello = request(&mut home);
    home.send(&wire::event("state", &())).unwrap();
    two.all_to_the_computer();
    assert!(matches!(computer.recv().unwrap(), Recv::Idle));
    home.send(&ok(hello.id)).unwrap();
    assert_eq!(answer(&mut computer), (1, true));
    assert_eq!(event(&mut computer), "state");
}

#[test]
fn a_link_is_begun_by_the_computer_alone_and_four_at_most() {
    let two = two();
    let hello = r#"{"m":"hello","p":{}}"#;
    let link = |n: usize| format!("{n:016x}/0");
    let mut held = vec![];
    for n in 0..LINKS {
        say(&two.computer, &link(n), hello);
        held.push(two.next().unwrap());
    }
    let fifth = say(&two.computer, &link(LINKS), hello);
    assert!(two.next().is_none());
    assert_eq!(no(&fifth), No::Busy);
    // One that ended makes room.
    held.pop();
    say(&two.computer, &link(LINKS), hello);
    assert!(two.next().is_some());
    // Neither in the middle of one nor under an odd name.
    for to in ["00000000000000aa/1", "aa/0", "", "00000000000000aa/x"] {
        let odd = say(&two.computer, to, hello);
        assert!(two.next().is_none());
        assert_eq!(no(&odd), No::NotHere, "{to}");
    }
    // And never by the home.
    let begun = say(&two.home, &link(1), hello);
    two.all_to_the_computer();
    assert_eq!(no(&begun), No::NotHere);
}

#[test]
fn a_goodbye_comes_after_everything_that_was_said() {
    let two = two();
    let (mut computer, mut home) = two.up();
    computer.send(&wire::request(2, "leave", &())).unwrap();
    assert!(two.next().is_none());
    let leave = request(&mut home);
    home.send(&wire::event("state", &())).unwrap();
    home.send(&ok(leave.id)).unwrap();
    let all_read = std::thread::spawn(move || {
        home.close_gracefully(Duration::from_secs(5));
        Instant::now()
    });
    two.all_to_the_computer();
    let mut heard = vec![];
    while let Some(line) = line(&mut computer) {
        heard.push(matches!(line, Incoming::Answer { id: Some(2), .. }));
    }
    heard.sort();
    assert_eq!(heard, [false, true], "the event and the answer");
    let began = Instant::now();
    assert!(all_read.join().unwrap() < began + Duration::from_secs(1));
    // It is over for the computer too, and a message to it has nowhere to go.
    assert!(computer.send(&wire::event("status", &())).is_err());
    let late = say(&two.computer, &format!("{}/2", computer.link), "{}");
    assert!(two.next().is_none());
    assert_eq!(no(&late), No::NotHere);
}

#[test]
fn a_no_and_the_end_of_the_line_end_the_link() {
    let two = two();
    let (mut computer, home) = two.up();
    // The home's thread is gone without a word that arrives.
    two.home_links.0.lock_ok().clear();
    computer.send(&wire::event("status", &())).unwrap();
    assert!(two.next().is_none());
    assert!(line(&mut computer).is_none());
    drop(home);

    let (mut computer, mut home) = two.up();
    two.home.end();
    assert!(line(&mut home).is_none());
    assert!(line(&mut computer).is_none());
    assert!(computer.send(&wire::event("status", &())).is_err());
}

#[test]
fn a_link_is_only_to_the_home_that_was_meant() {
    let two = two();
    let client = Client::new(&crate::identity::Identity::generate()).unwrap();
    let link = || Over::Talks(Box::new(two.links.begin(&two.computer)));
    assert!(link().prove(&client, digest(&two.computer.peer)).is_ok());
    let another = link().prove(&client, [7; 32]);
    assert!(matches!(another, Err(ConnectError::KeyMismatch { .. })));
}
