use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::heard::{Heard, Trouble};
use super::keep::{next_wait, words, Keeper, Machine, NotBrought, Turn};
use super::{fits, may, new_lines, Files, Report, State};
use crate::os::way_in::{arguments, ids, settings, Wall, NO_WALL};

/// The home's word, and the lock.
mod agreed;
/// The program fetched and checked.
mod brought;

const REGISTERED: &str =
    r#"{"level":"info","connIndex":0,"message":"Registered tunnel connection"}"#;
const LOST: &str = r#"{"level":"error","connIndex":0,"message":"Connection terminated"}"#;
const RULES: &str =
    r#"{"level":"info","version":3,"config":"{}","message":"Updated to new configuration"}"#;
const NO_FRONT: &str = r#"{"level":"error","connIndex":0,"error":"Unable to reach the origin service. The service may be down: dial unix /tunnel.sock: connect: connection refused"}"#;

/// The server's answer to a key.
fn refused(why: &str) -> String {
    let said = "Register tunnel error from server side";
    format!(r#"{{"level":"error","connIndex":0,"error":"{why}","message":"{said}"}}"#)
}

fn precheck(component: &str, status: &str) -> String {
    format!(r#"{{"message":"precheck","component":"{component}","status":"{status}"}}"#)
}

fn port_closed() -> Vec<String> {
    vec![
        precheck("DNS Resolution", "pass"),
        precheck("UDP Connectivity", "fail"),
        precheck("TCP Connectivity", "fail"),
        r#"{"message":"precheck complete","hard_fail":true}"#.into(),
    ]
}

/// A computer that is only counted on.
struct Pretend {
    now: u64,
    wanted: Option<&'static str>,
    door: Option<&'static str>,
    opened: Option<u64>,
    newer: bool,
    brought: Result<String, NotBrought>,
    starts: Result<(), String>,
    says: Vec<String>,
    runs: bool,
    there: bool,
    did: Vec<String>,
}

impl Pretend {
    fn new() -> Self {
        Self {
            now: 1000,
            wanted: Some("one"),
            door: Some("socket"),
            opened: None,
            newer: false,
            brought: Ok("1".into()),
            starts: Ok(()),
            says: vec![],
            runs: false,
            there: false,
            did: vec![],
        }
    }

    fn started(&self) -> usize {
        self.did.iter().filter(|d| *d == "start").count()
    }
}

impl Machine for Pretend {
    fn now(&self) -> u64 {
        self.now
    }
    fn wanted(&self) -> Option<String> {
        self.wanted.map(String::from)
    }
    fn door(&self) -> Option<String> {
        self.door.map(String::from)
    }
    fn opened(&self) -> Option<u64> {
        self.opened
    }
    fn newer(&self) -> bool {
        self.newer
    }
    fn bring(&mut self) -> Result<String, NotBrought> {
        self.did.push("bring".into());
        self.newer = false;
        self.there = true;
        self.brought.clone()
    }
    fn start(&mut self, _: &Turn) -> Result<(), String> {
        self.did.push("start".into());
        self.runs = self.starts.is_ok();
        self.starts.clone()
    }
    fn lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.says)
    }
    fn runs(&mut self) -> bool {
        self.runs
    }
    fn stop(&mut self) -> Result<(), String> {
        self.did.push("stop".into());
        self.runs = false;
        Ok(())
    }
    fn there(&self) -> bool {
        self.there
    }
    fn clear(&mut self) -> Result<(), String> {
        self.did.push("clear".into());
        (self.runs, self.there) = (false, false);
        Ok(())
    }
}

fn state(k: &mut Keeper, m: &mut Pretend) -> Option<State> {
    k.look(m).map(|r| r.state)
}

/// One that answers.
fn up() -> (Keeper, Pretend) {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    assert_eq!(state(&mut k, &mut m), Some(State::Starting));
    m.says = vec![REGISTERED.into()];
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Connected));
    (k, m)
}

/// Looks every two seconds until it is started again. How long that took.
fn until_started(k: &mut Keeper, m: &mut Pretend) -> u64 {
    let (from, had) = (m.now, m.started());
    while m.started() == had {
        m.now += 2;
        k.look(m);
        assert!(m.now < from + 10_000, "it is never started again");
    }
    m.now - from
}

#[test]
fn nothing_is_fetched_until_an_address_leads_here() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    m.wanted = None;
    assert_eq!(k.look(&mut m), None);
    assert!(m.did.is_empty(), "{:?}", m.did);
    m.wanted = Some("one");
    assert_eq!(state(&mut k, &mut m), Some(State::Starting));
    assert_eq!(m.did, ["bring", "start"]);
}

#[test]
fn it_waits_for_the_front_and_starts_anew_with_another() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    m.door = None;
    assert_eq!(state(&mut k, &mut m), Some(State::Starting));
    assert_eq!(m.started(), 0);

    let changes: [fn(&mut Pretend); 2] =
        [|m| m.door = Some("another"), |m| m.wanted = Some("another")];
    for change in changes {
        let (mut k, mut m) = up();
        change(&mut m);
        m.now += 2;
        m.did.clear();
        k.look(&mut m);
        assert_eq!(m.did, ["stop", "bring", "start"]);
    }
}

#[test]
fn killed_it_starts_again_slower_each_time() {
    let (mut k, mut m) = up();
    let mut waits = vec![];
    for _ in 0..10 {
        m.runs = false;
        m.now += 2;
        assert_eq!(state(&mut k, &mut m), Some(State::Stopped));
        waits.push(until_started(&mut k, &mut m));
    }
    assert_eq!(waits, [2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);

    // After a good while it is a new trouble.
    m.says = vec![REGISTERED.into()];
    for _ in 0..400 {
        m.now += 2;
        k.look(&mut m);
    }
    m.runs = false;
    m.now += 2;
    k.look(&mut m);
    assert_eq!(until_started(&mut k, &mut m), 2);
    assert_eq!(next_wait(u64::MAX, 300), 300);
}

#[test]
fn after_a_sleep_it_comes_back() {
    // It waited long, and the computer slept through it.
    let (mut k, mut m) = up();
    for _ in 0..8 {
        m.runs = false;
        m.now += 2;
        k.look(&mut m);
        until_started(&mut k, &mut m);
    }
    m.runs = false;
    m.now += 2;
    k.look(&mut m);
    m.now += 100;
    k.look(&mut m);
    assert!(m.runs, "the old wait does not count after a sleep");

    // Up, but dead since the sleep: started again soon, not in minutes.
    let (mut k, mut m) = up();
    m.now += 8 * 3600;
    m.says = vec![LOST.into()];
    assert_eq!(state(&mut k, &mut m), Some(State::Starting));
    assert!(until_started(&mut k, &mut m) <= 40);

    // It found its own way back.
    let (mut k, mut m) = up();
    m.now += 8 * 3600;
    m.says = vec![LOST.into(), REGISTERED.into()];
    assert_eq!(state(&mut k, &mut m), Some(State::Connected));
    assert_eq!(m.started(), 1);
}

#[test]
fn a_network_that_blocks_the_port_is_said() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    k.look(&mut m);
    m.says = port_closed();
    m.now += 2;
    let r = k.look(&mut m).unwrap();
    assert_eq!(r.state, State::Blocked);
    assert!(r.said.contains("7844"), "{}", r.said);
    // Or our list of Cloudflare's addresses is old: nobody can tell from here.
    assert!(r.said.contains("Either this network"), "{}", r.said);
    // It stays said while it stands still, and the next start answers.
    m.runs = false;
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Blocked));
    until_started(&mut k, &mut m);
    m.says = vec![REGISTERED.into()];
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Connected));
}

#[test]
fn another_file_is_said_and_never_started() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    m.brought = Err(NotBrought::Wrong);
    assert_eq!(state(&mut k, &mut m), Some(State::WrongFile));
    for _ in 0..100 {
        m.now += 2;
        assert_eq!(state(&mut k, &mut m), Some(State::WrongFile));
    }
    // Nor after a sleep.
    m.now += 100;
    assert_eq!(state(&mut k, &mut m), Some(State::WrongFile));
    let brought = m.did.iter().filter(|d| *d == "bring").count();
    assert_eq!((m.started(), brought), (0, 1));
}

#[test]
fn without_the_wall_it_is_not_up() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    m.starts = Err("the unit failed".into());
    m.says = vec![format!(r#"{{"level":"error","message":"{NO_WALL}"}}"#)];
    let r = k.look(&mut m).unwrap();
    assert_eq!((r.state, m.runs), (State::NoWall, false));
    assert_eq!(r.said, words(State::NoWall));
}

#[test]
fn the_last_address_gone_takes_all_of_it() {
    let (mut k, mut m) = up();
    m.wanted = None;
    m.now += 2;
    m.did.clear();
    assert_eq!(k.look(&mut m), None);
    assert_eq!(m.did, ["clear"]);
    assert!(!m.runs && !m.there);
    m.now += 2;
    assert_eq!(k.look(&mut m), None);
    assert_eq!(m.did, ["clear"]);
}

#[test]
fn a_later_version_comes_while_this_one_goes_on() {
    let (mut k, mut m) = up();
    m.newer = true;
    m.now += 2;
    m.did.clear();
    k.look(&mut m);
    assert_eq!(m.did, ["bring", "stop", "bring", "start"]);
    // One that is not right stops nothing.
    let (mut k, mut m) = up();
    (m.newer, m.brought) = (true, Err(NotBrought::Wrong));
    m.now += 2;
    m.did.clear();
    assert_eq!(state(&mut k, &mut m), Some(State::Connected));
    assert_eq!(m.did, ["bring"]);
}

#[test]
fn what_it_says_is_understood() {
    let after = |lines: &[String]| {
        let mut h = Heard::default();
        lines.iter().for_each(|l| h.line(l));
        (h.answers(), h.trouble)
    };
    let said = |l: &str| vec![l.to_string()];
    assert_eq!(after(&said("not JSON")), (false, None));
    assert_eq!(after(&said(REGISTERED)), (true, None));
    assert_eq!(
        after(&[said(REGISTERED), said(LOST)].concat()),
        (false, None)
    );
    for (why, trouble) in [
        ("Unauthorized: Invalid tunnel secret", Trouble::Refused),
        ("Unauthorized: Tunnel not found", Trouble::Refused),
        (
            "RateLimitExceeded: tunnel connection limit exceeded",
            Trouble::NotNow,
        ),
        ("the server is busy", Trouble::NotNow),
    ] {
        assert_eq!(after(&said(&refused(why))), (false, Some(trouble)), "{why}");
    }
    assert_eq!(after(&port_closed()), (false, Some(Trouble::Blocked)));
    let mut no_names = port_closed();
    no_names[0] = precheck("DNS Resolution", "fail");
    assert_eq!(after(&no_names), (false, Some(Trouble::Offline)));
    // Its first look is of no weight once it answers.
    let both = [said(REGISTERED), port_closed()].concat();
    assert_eq!(after(&both), (true, None));
    // Two lines, and one goes.
    let second = REGISTERED.replace(":0", ":1");
    let both = [said(REGISTERED), said(&second), said(LOST)].concat();
    assert_eq!(after(&both), (true, None));
}

#[test]
fn its_settings_have_one_rule_and_its_key_is_never_a_word() {
    let door = Path::new("/a \"b\"/tunnel.sock");
    let v: serde_json::Value = serde_json::from_str(&settings(door)).unwrap();
    assert_eq!(v["ingress"].as_array().unwrap().len(), 1);
    assert_eq!(v["ingress"][0]["service"], "unix:/a \"b\"/tunnel.sock");
    assert_eq!(v["no-autoupdate"], true);

    // The whole of it: the key is a file, its page of numbers is for this
    // computer alone, and nobody at the account looks into this computer with it.
    let words = arguments(Path::new("/s"), Path::new("/k")).join(" ");
    assert_eq!(
        words,
        "tunnel --no-autoupdate --config /s --metrics 127.0.0.1:0 \
         --management-diagnostics=false --output json --loglevel info \
         --grace-period 5s run --token-file /k"
    );
}

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        let at = std::env::temp_dir().join(format!("way-in-{}", crate::util::mint_id()));
        std::fs::create_dir_all(&at).unwrap();
        Self(at)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn key(tunnel: &str, secret: &str) -> String {
    use base64::Engine;
    let text = format!(r#"{{"a":"acc","t":"{tunnel}","s":"{secret}"}}"#);
    base64::engine::general_purpose::STANDARD.encode(text)
}

#[test]
fn a_key_is_kept_for_its_tunnel_and_goes_at_once() {
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    let one = key("aaaa-1111", "c2VjcmV0");
    assert!(fits("aaaa-1111", &one).is_ok());
    for (tunnel, key) in [
        ("bbbb-2222", one.as_str()),
        ("aaaa-1111", "c2VjcmV0"),
        ("aaaa-1111", ""),
        ("--url", &key("--url", "c2VjcmV0")),
        ("aaaa-1111", &key("aaaa-1111", "")),
    ] {
        let why = files.keep("here", tunnel, key).unwrap_err();
        assert!(!why.contains("c2VjcmV0") && (key.is_empty() || !why.contains(key)));
    }
    assert!(files.wanted().is_none());

    files.keep("here", "aaaa-1111", &one).unwrap();
    let first = files.wanted().unwrap();
    assert_eq!(std::fs::read_to_string(files.key()).unwrap(), one);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(files.key()).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
    }
    // The same again starts nothing anew; another key does.
    files.keep("here", "aaaa-1111", &one).unwrap();
    assert_eq!(files.wanted().unwrap(), first);
    let other = key("aaaa-1111", "b3RoZXI=");
    files.keep("here", "aaaa-1111", &other).unwrap();
    assert_ne!(files.wanted().unwrap().turn, first.turn);

    files.gone(|| Ok(())).unwrap();
    assert!(files.wanted().is_none() && !files.key().exists());
    files.gone(|| Ok(())).unwrap();
}

/// "Lead to this computer" is said when somebody saw it, and not before.
#[test]
fn it_is_connected_and_answers_only_once_it_was_opened_from_outside() {
    let (mut k, mut m) = up();
    let r = k.look(&mut m).unwrap();
    assert!(r.said.contains("connected to Cloudflare"), "{}", r.said);
    // Of a line that stood before this one.
    m.opened = Some(m.now - 100);
    assert_eq!(state(&mut k, &mut m), Some(State::Connected));
    m.opened = Some(m.now);
    let r = k.look(&mut m).unwrap();
    assert_eq!(r.state, State::Answering);
    assert_eq!(r.said, words(State::Answering));
    assert!(!words(State::Connected).contains("Nobody"));
    // It lost its line and has another: nobody opened anything by that one.
    m.now += 10;
    m.says = vec![LOST.into()];
    k.look(&mut m);
    m.now += 2;
    m.says = vec![REGISTERED.into()];
    assert_eq!(state(&mut k, &mut m), Some(State::Connected));
}

/// The home opens it the moment the line stands, and the look comes after.
#[test]
fn opened_before_the_look_that_saw_the_line_counts() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    k.look(&mut m);
    m.says = vec![REGISTERED.into()];
    m.opened = Some(m.now + 1);
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Answering));
}

/// As cloudflared 2026.12.2 writes it. It says so for ever and tries no tunnel.
#[test]
fn what_our_wall_does_not_let_out_is_said() {
    let line = |why: &str| {
        let error =
            format!("fetch /v1/root-ca: Get \"https://api.cftunnel.com/v1/root-ca\": {why}");
        let said = "Bootstrap request failed; retrying";
        serde_json::json!({ "level": "warn", "error": error, "message": said }).to_string()
    };
    let closed = line("dial tcp 104.18.0.109:443: i/o timeout");
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    k.look(&mut m);
    m.says = vec![closed.clone()];
    m.now += 2;
    let r = k.look(&mut m).unwrap();
    assert_eq!(r.state, State::NeedsUpdate);
    assert_eq!(r.said, words(State::NeedsUpdate));
    // Given up and started again and again, it is never "has stopped".
    for _ in 0..200 {
        m.now += 2;
        m.says = vec![closed.clone()];
        let now = state(&mut k, &mut m).unwrap();
        assert!(
            [State::NeedsUpdate, State::Starting].contains(&now),
            "{now:?}"
        );
    }
    assert!(m.started() > 1);

    let mut heard = Heard::default();
    for why in [
        "dial tcp: lookup api.cftunnel.com on 1.0.0.1:53: i/o timeout",
        "dial tcp 104.18.0.109:443: connect: network is unreachable",
    ] {
        heard.line(&line(why));
        assert_eq!(heard.trouble, Some(Trouble::Offline), "{why}");
    }
}

#[test]
fn other_rules_from_the_account_and_a_front_that_is_silent_are_said() {
    let (mut k, mut m) = up();
    m.opened = Some(m.now);
    m.says = vec![NO_FRONT.into()];
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::FrontSilent));
    m.now += 30;
    assert_eq!(state(&mut k, &mut m), Some(State::FrontSilent));
    m.now += 40;
    assert_eq!(state(&mut k, &mut m), Some(State::Answering));
    // Its rules are not taken back while it runs.
    m.says = vec![RULES.into()];
    m.now += 2;
    let r = k.look(&mut m).unwrap();
    assert_eq!(r.state, State::OtherRules);
    assert!(r.said.contains("Cloudflare account"), "{}", r.said);
    m.now += 1000;
    assert_eq!(state(&mut k, &mut m), Some(State::OtherRules));
    assert_eq!(m.started(), 1);
}

/// A person makes an address again only where that helps.
#[test]
fn a_refusal_for_a_moment_is_not_the_end_of_the_address() {
    let said = |line: String| {
        let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
        k.look(&mut m);
        (m.says, m.runs) = (vec![line], false);
        m.now += 2;
        k.look(&mut m).unwrap().said
    };
    let key = said(refused("Unauthorized: Tunnel not found"));
    assert!(key.contains("Make the address again"), "{key}");
    let busy = said(refused(
        "RateLimitExceeded: tunnel connection limit exceeded",
    ));
    assert!(
        busy.contains("tries again") && !busy.contains("Make"),
        "{busy}"
    );
    let names = precheck("DNS Resolution", "fail");
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    k.look(&mut m);
    m.says = vec![
        names,
        r#"{"message":"precheck complete","hard_fail":true}"#.into(),
    ];
    m.now += 2;
    let r = k.look(&mut m).unwrap().said;
    assert!(r.contains("cannot find Cloudflare"), "{r}");
}

/// One from before the agent was started again has the front's old door.
#[test]
fn one_that_still_runs_is_stopped_at_the_first_look() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    m.runs = true;
    k.look(&mut m);
    assert_eq!(m.did, ["stop", "bring", "start"]);
}

/// Cloudflare deletes no tunnel that is connected: who closes the last address
/// hears "gone" when the program has ended, and nothing starts it meanwhile.
#[test]
fn the_last_address_is_gone_once_the_program_has_ended() {
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    let one = key("aaaa-1111", "b25l");
    for by_the_home in [false, true] {
        let leave = |stop: &dyn Fn() -> Result<(), String>| match by_the_home {
            true => files.agree(None, stop).map(drop),
            false => files.gone(stop),
        };
        files.keep("here", "aaaa-1111", &one).unwrap();
        let turn = files.wanted().unwrap().turn;
        let tries = AtomicUsize::new(0);
        let start = || {
            files.begin(Some("here"), &turn, || {
                tries.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        };
        start().unwrap();
        assert!(files
            .begin(Some("here"), "older", || panic!("started"))
            .is_err());
        let stops = AtomicUsize::new(0);
        leave(&|| {
            assert!(!files.key().exists() && files.wanted().is_none());
            stops.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
        .unwrap();
        assert_eq!(stops.load(Ordering::SeqCst), 1);
        assert!(start().is_err());
        assert_eq!(tries.load(Ordering::SeqCst), 1);

        // One that does not end is said, and its key is gone all the same.
        files.keep("here", "aaaa-1111", &one).unwrap();
        let why = leave(&|| Err("it still runs".into())).unwrap_err();
        assert!(why.contains("may still stand: it still runs"), "{why}");
        assert!(!files.key().exists());
    }
}

/// What was waited for before was a start: it holds up no leaving.
#[test]
fn a_wrong_program_does_not_hold_up_the_leaving() {
    let (mut k, mut m) = (Keeper::new(Wall::Whole), Pretend::new());
    m.brought = Err(NotBrought::Wrong);
    assert_eq!(state(&mut k, &mut m), Some(State::WrongFile));
    (m.wanted, m.there) = (None, true);
    m.now += 2;
    assert_eq!(k.look(&mut m), None);
    assert!(!m.there);
}

/// While the last one is taken away somebody makes another: it stays, and
/// whoever made it is not told "made" for one that is then deleted.
#[test]
fn an_address_made_during_a_removal_stays() {
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    let (one, two) = (key("aaaa-1111", "b25l"), key("bbbb-2222", "dHdv"));
    files.keep("here", "aaaa-1111", &one).unwrap();
    files.gone(|| Ok(())).unwrap();
    let (begun, wait) = std::sync::mpsc::channel();
    let other = files.clone();
    let (second, made) = (two.clone(), Arc::new(AtomicUsize::new(0)));
    let done = made.clone();
    let person = std::thread::spawn(move || {
        wait.recv().unwrap();
        let said = other.keep("here", "bbbb-2222", &second);
        done.store(1, Ordering::SeqCst);
        said
    });
    let leave = || {
        begun.send(()).unwrap();
        // The job stops and the account goes: that takes seconds.
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!(made.load(Ordering::SeqCst), 0, "it did not wait");
        Ok(())
    };
    files.clear(Some("here"), leave).unwrap();
    person.join().unwrap().unwrap();
    assert_eq!(files.wanted().unwrap().tunnel, "bbbb-2222");
    assert_eq!(std::fs::read_to_string(files.key()).unwrap(), two);

    // Made after it was decided and before it began: nothing is taken away.
    files
        .clear(Some("here"), || {
            panic!("the job of a new address was taken")
        })
        .unwrap();
    assert!(files.key().exists());
}

/// A disk that was copied or restored has the key, and opens nothing with it.
#[test]
fn on_another_computer_a_key_is_taken_away() {
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    files
        .keep("here", "aaaa-1111", &key("aaaa-1111", "b25l"))
        .unwrap();
    assert!(files.wanted_on(Some("here")).is_some());
    assert!(files.wanted_on(Some("there")).is_none());
    // One that cannot say which it is loses nothing by that.
    assert!(files.wanted_on(None).is_some());
    files.clear(None, || panic!("taken")).unwrap();
    files.clear(Some("there"), || Ok(())).unwrap();
    assert!(!files.dir.exists());

    let uuid = "564D1F2A-0000-1111-2222-333344445555";
    let serial = "  |   \"IOPlatformSerialNumber\" = \"X\"\n";
    let said = format!("{serial}  |   \"IOPlatformUUID\" = \"{uuid}\"\n");
    assert_eq!(ids::mac(&said), Some(uuid));
    assert_eq!(ids::mac("\"IOPlatformUUID\" = \"\"\n"), None);
    assert_ne!(ids::named(uuid), ids::named("another"));
    assert!(!ids::named(uuid).contains("564"));
}

#[test]
fn an_address_was_opened_for_as_long_as_there_is_one() {
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    files.opened(true, 5).unwrap();
    assert!(!files.dir.exists());
    files
        .keep("here", "aaaa-1111", &key("aaaa-1111", "b25l"))
        .unwrap();
    let said = || std::fs::read_to_string(files.opened_path()).unwrap();
    files.opened(true, 5).unwrap();
    assert_eq!(said(), "5");
    files.opened(false, 6).unwrap();
    assert_eq!(said(), "");
}

/// Until the wall was seen to hold on a real Mac.
#[test]
fn no_address_where_the_wall_was_not_tried() {
    let why = may(false).unwrap_err();
    assert!(why.contains("on a Mac cannot have an address"), "{why}");
    assert!(may(true).is_ok());
}

#[test]
fn its_log_is_read_on_and_emptied() {
    let folder = Folder::new();
    let log = folder.0.join("log");
    assert_eq!(new_lines(&log, 0, 100), (vec![], 0));
    std::fs::write(&log, "one\ntwo\nthr").unwrap();
    let (lines, at) = new_lines(&log, 0, 100);
    assert_eq!((lines, at), (vec!["one".to_string(), "two".into()], 8));
    let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    f.write_all(b"ee\n").unwrap();
    // Past the most it is emptied, and whoever writes goes on at its end.
    assert_eq!(new_lines(&log, at, 9), (vec!["three".to_string()], 0));
    f.write_all(b"four\n").unwrap();
    assert_eq!(new_lines(&log, 0, 9), (vec!["four".to_string()], 5));
}

#[test]
fn an_account_gets_a_number_that_is_free() {
    let users = "_a  300\nroot  0\n_uru-tunnel  302\nme  501\n";
    assert_eq!(ids::free(&[users, "staff  301\n"]), Some(303));
    assert_eq!(ids::of("_uru-tunnel", users), Some(302));
    assert_eq!(ids::of("_uru", users), None);
    let full: String = (300..400).map(|n| format!("x{n} {n}\n")).collect();
    assert_eq!(ids::free(&[&full]), None);
}

#[test]
fn a_report_is_read_as_it_was_written() {
    let r = Report {
        state: State::WrongFile,
        said: words(State::WrongFile).into(),
        version: None,
        wall: Wall::Whole,
    };
    let text = serde_json::to_string(&r).unwrap();
    assert!(text.contains("\"wrong-file\""), "{text}");
    assert_eq!(serde_json::from_str::<Report>(&text).unwrap(), r);
}
