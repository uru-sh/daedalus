use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use daedalus_pins::{Build, List, Release, Thing};
use sha2::{Digest as _, Sha256};

use super::heard::{Heard, Trouble};
use super::keep::{next_wait, words, Keeper, Machine, NotBrought, Turn};
use super::{bring, fits, new_lines, Files, Report, State};
use crate::os::way_in::{arguments, ids, settings, NO_WALL};

const REGISTERED: &str =
    r#"{"level":"info","connIndex":0,"message":"Registered tunnel connection"}"#;
const LOST: &str = r#"{"level":"error","connIndex":0,"message":"Connection terminated"}"#;
const REFUSED: &str =
    r#"{"level":"error","connIndex":0,"message":"Register tunnel error from server side"}"#;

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
    networks: Vec<String>,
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
            networks: vec![],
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
    fn networks(&self) -> Vec<String> {
        self.networks.clone()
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
    let (mut k, mut m) = (Keeper::new(true), Pretend::new());
    assert_eq!(state(&mut k, &mut m), Some(State::Starting));
    m.says = vec![REGISTERED.into()];
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Answering));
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
    let (mut k, mut m) = (Keeper::new(true), Pretend::new());
    m.wanted = None;
    assert_eq!(k.look(&mut m), None);
    assert!(m.did.is_empty(), "{:?}", m.did);
    m.wanted = Some("one");
    assert_eq!(state(&mut k, &mut m), Some(State::Starting));
    assert_eq!(m.did, ["bring", "start"]);
}

#[test]
fn it_waits_for_the_front_and_starts_anew_with_another() {
    let (mut k, mut m) = (Keeper::new(true), Pretend::new());
    m.door = None;
    assert_eq!(state(&mut k, &mut m), Some(State::Starting));
    assert_eq!(m.started(), 0);

    let changes: [fn(&mut Pretend); 3] = [
        |m| m.door = Some("another"),
        |m| m.wanted = Some("another"),
        |m| m.networks = vec!["2001:db8::/48".into()],
    ];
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
    assert_eq!(state(&mut k, &mut m), Some(State::Answering));
    assert_eq!(m.started(), 1);
}

#[test]
fn a_network_that_blocks_the_port_is_said() {
    let (mut k, mut m) = (Keeper::new(true), Pretend::new());
    k.look(&mut m);
    m.says = port_closed();
    m.now += 2;
    let r = k.look(&mut m).unwrap();
    assert_eq!(r.state, State::Blocked);
    assert!(r.said.contains("7844"), "{}", r.said);
    // It stays said while it stands still, and the next start answers.
    m.runs = false;
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Blocked));
    until_started(&mut k, &mut m);
    m.says = vec![REGISTERED.into()];
    m.now += 2;
    assert_eq!(state(&mut k, &mut m), Some(State::Answering));
}

#[test]
fn another_file_is_said_and_never_started() {
    let (mut k, mut m) = (Keeper::new(true), Pretend::new());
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
    let (mut k, mut m) = (Keeper::new(true), Pretend::new());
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
    assert_eq!(state(&mut k, &mut m), Some(State::Answering));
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
    assert_eq!(after(&said(REFUSED)), (false, Some(Trouble::Refused)));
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

    let words = arguments(Path::new("/s"), Path::new("/k"));
    assert!(words.contains(&"--no-autoupdate".to_string()));
    let at = words.iter().position(|w| w == "--token-file").unwrap();
    assert_eq!(words[at + 1], "/k");
    assert!(!words.iter().any(|w| w == "--token"));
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
        let why = files.keep(tunnel, key).unwrap_err();
        assert!(!why.contains("c2VjcmV0") && (key.is_empty() || !why.contains(key)));
    }
    assert!(files.wanted().is_none());

    files.keep("aaaa-1111", &one).unwrap();
    let first = files.wanted().unwrap();
    assert_eq!(std::fs::read_to_string(files.key()).unwrap(), one);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(files.key()).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
    }
    // The same again starts nothing anew; another key does.
    files.keep("aaaa-1111", &one).unwrap();
    assert_eq!(files.wanted().unwrap(), first);
    let other = key("aaaa-1111", "b3RoZXI=");
    files.keep("aaaa-1111", &other).unwrap();
    assert_ne!(files.wanted().unwrap().turn, first.turn);

    files.gone().unwrap();
    assert!(files.wanted().is_none() && !files.key().exists());
    files.gone().unwrap();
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
        walled: true,
    };
    let text = serde_json::to_string(&r).unwrap();
    assert!(text.contains("\"wrong-file\""), "{text}");
    assert_eq!(serde_json::from_str::<Report>(&text).unwrap(), r);
}

/// Its maker, on this computer: gives `body` to whoever asks, and says it is
/// `says` long.
fn maker(body: Vec<u8>, says: usize) -> (String, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}/its-maker/program/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            count.fetch_add(1, Ordering::SeqCst);
            let _ = c.read(&mut [0; 4096]);
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {says}\r\n\r\n"
            );
            let _ = c.write_all(&body);
        }
    });
    (at, asked)
}

fn list(version: &str, from: &str, system: &str, body: &[u8]) -> List {
    let digest = format!("sha256:{}", hex::encode(Sha256::digest(body)));
    let build: Build =
        serde_json::from_value(serde_json::json!({ "digest": digest, "size": body.len() }))
            .unwrap();
    let now = Release {
        version: version.into(),
        from: Some(from.into()),
        builds: BTreeMap::from([(system.to_string(), build)]),
        data: daedalus_pins::Data::None,
        ..Default::default()
    };
    let thing = Thing {
        now,
        ..Default::default()
    };
    List {
        format: 1,
        made: String::new(),
        until: String::new(),
        things: BTreeMap::from([(bring::THING.to_string(), thing)]),
    }
}

fn program(folder: &Folder, system: &'static str) -> bring::Program {
    bring::Program {
        at: folder.0.join("program").join("way-in"),
        note: folder.0.join("program.json"),
        system,
        http: ureq::Agent::new(),
    }
}

#[test]
fn the_program_is_the_one_of_the_list_or_none() {
    let folder = Folder::new();
    let p = program(&folder, "linux-x64");
    let bring = |l: &List| p.bring(&[l], &|| false);
    let good = b"the program".to_vec();
    let wrong = b"a program!!".to_vec();

    // Another file of the same size, a longer one, and one that was cut.
    let (from, _) = maker(wrong.clone(), good.len());
    let one = list("1", &from, "linux-x64", &good);
    assert_eq!(bring(&one), Err(NotBrought::Wrong));
    let (from, _) = maker(b"the program and more".to_vec(), 20);
    let one = list("1", &from, "linux-x64", &good);
    assert_eq!(bring(&one), Err(NotBrought::Wrong));
    let (from, _) = maker(b"the".to_vec(), 3);
    let cut = bring(&list("1", &from, "linux-x64", &good));
    assert!(matches!(cut, Err(NotBrought::Said(_))), "{cut:?}");
    let left = std::fs::read_dir(folder.0.join("program")).unwrap();
    assert_eq!(left.count(), 0);

    let (from, asked) = maker(good.clone(), good.len());
    let one = list("1", &from, "linux-x64", &good);
    assert_eq!(bring(&one), Ok("1".into()));
    assert_eq!(std::fs::read(&p.at).unwrap(), good);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&p.at).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111, "{mode:o}");
    }
    // It is here: nobody is asked.
    assert_eq!(bring(&one), Ok("1".into()));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    // Somebody changed it: it comes again before it is started.
    std::fs::write(&p.at, b"the pr0gram").unwrap();
    assert_eq!(bring(&one), Ok("1".into()));
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    assert_eq!(std::fs::read(&p.at).unwrap(), good);

    // A later one that is not right: the tested one that is here goes on.
    let (from, _) = maker(wrong, good.len());
    let two = list("2", &from, "linux-x64", b"the 2nd one");
    assert_eq!(p.next(&[&two]).unwrap().version, "2");
    assert_eq!(bring(&two), Ok("1".into()));
    assert_eq!(std::fs::read(&p.at).unwrap(), good);
}

/// One file in a `.tgz`, as its maker packs it for a Mac.
fn packed(name: &str, body: &[u8]) -> Vec<u8> {
    let mut head = [0u8; 512];
    head[..name.len()].copy_from_slice(name.as_bytes());
    head[100..107].copy_from_slice(b"0000755");
    head[124..135].copy_from_slice(format!("{:011o}", body.len()).as_bytes());
    head[136..147].copy_from_slice(b"00000000000");
    head[148..156].copy_from_slice(b"        ");
    head[156] = b'0';
    head[257..265].copy_from_slice(b"ustar\x0000");
    let sum: u32 = head.iter().map(|b| u32::from(*b)).sum();
    head[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
    let mut tar = [&head[..], body].concat();
    tar.resize(tar.len().next_multiple_of(512) + 1024, 0);
    let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    z.write_all(&tar).unwrap();
    z.finish().unwrap()
}

#[test]
fn for_a_mac_it_is_unpacked() {
    let folder = Folder::new();
    let p = program(&folder, "mac-arm64");
    let file = packed("program", b"the program");
    let (from, _) = maker(file.clone(), file.len());
    let one = list("1", &from, "mac-arm64", &file);
    assert_eq!(p.bring(&[&one], &|| false), Ok("1".into()));
    assert_eq!(std::fs::read(&p.at).unwrap(), b"the program");
    assert_eq!(p.bring(&[&one], &|| false), Ok("1".into()));
}

#[test]
fn the_tested_list_has_it_for_each_system_that_runs_apps() {
    let list = crate::node::tested::built_in();
    let now = &list.things[bring::THING].now;
    let from = now.from.as_deref().unwrap();
    let name = bring::own_name(from).unwrap();
    let version = &now.version;
    let makers = format!("https://github.com/cloudflare/{name}/releases/download/{version}/");
    assert_eq!(from, makers);
    for system in ["linux-x64", "linux-arm64", "mac-x64", "mac-arm64"] {
        assert!(bring::file_for(system).is_some());
        assert!(now.builds[system].size > 1 << 20, "{system}");
    }
}
