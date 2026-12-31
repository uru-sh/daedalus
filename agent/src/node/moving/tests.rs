//! The move with real processes and real locks, over a pretend computer: folders
//! for the places, and this test for the service manager, which starts what is
//! registered, starts it again when it ends, and cuts the power.

mod rules;

use super::steps::{Mover, Record, Step, Times, Turn, TRIES};
use crate::core::moving::{the_folder, Hands, Places};
use crate::util::{Shutdown, CUT_AT};
use anyhow::{bail, Result};
use std::fs::{self, File};
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const KEY: &str = "the key of this computer";
const PLACE: &str = "its home, and its place there";

/// One pretend computer.
#[derive(Clone)]
struct World(PathBuf);

impl World {
    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn has(&self, name: &str) -> bool {
        self.at(name).exists()
    }
    fn read(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.at(name)).ok()
    }
    fn write(&self, name: &str, text: &str) {
        let part = self.at(&format!("{name}.{}", std::process::id()));
        fs::write(&part, text).unwrap();
        fs::rename(part, self.at(name)).unwrap();
    }
    fn gone(&self, name: &str) {
        let _ = fs::remove_file(self.at(name));
    }
    fn bad(&self, what: &str) {
        fs::write(self.at("bad"), what).unwrap();
    }
    fn wait(&self, what: &str, so: impl Fn() -> bool) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(20);
        while !so() {
            if Instant::now() > end {
                bail!("waited for {what}");
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        Ok(())
    }

    /// As the Mac has it: the old program is inside the old data.
    fn inside(&self) -> bool {
        self.has("a-mac")
    }
    fn program(&self, who: &str) -> PathBuf {
        match (who, self.inside()) {
            ("old", true) => self.at("data-old/program"),
            _ => self.at(&format!("programs-{who}/program")),
        }
    }
    fn mover(&self, stop: Shutdown) -> Mover<Pretend> {
        let at = Places {
            old: self.at("data-old"),
            new: self.at("data-new"),
            records: self.at("programs-new"),
            open_blocks: self.has("a-pc"),
        };
        let watch = match self.has("new-is-broken") {
            true => 300,
            false => 20_000,
        };
        let times = Times {
            says: Duration::from_secs(20),
            watch: Duration::from_millis(watch),
            lock: Duration::from_secs(5),
            look: Duration::from_millis(3),
            room: if self.has("full") { u64::MAX } else { 0 },
        };
        Mover::new(at, times, Pretend(self.clone()), stop)
    }
    fn record(&self) -> Option<Record> {
        self.mover(Shutdown::new()).record()
    }
    fn folder(&self) -> PathBuf {
        the_folder(self.at("data-old"), self.at("data-new"))
    }
}

/// What the pretend service manager and the pretend apps do for the steps.
struct Pretend(World);

impl Pretend {
    fn stop(&self, who: &str) -> Result<()> {
        self.0.write(&format!("stopped-{who}"), "");
        // This one stays, also when it is started again.
        self.0.write(&format!("was-stopped-{who}"), "");
        self.0
            .wait("a stop", || !self.0.has(&format!("runs-{who}")))
    }
}

impl Hands for Pretend {
    fn folder(&mut self) -> Result<()> {
        Ok(fs::create_dir_all(self.0.at("programs-new"))?)
    }

    fn put(&mut self) -> Result<()> {
        let w = &self.0;
        if fs::read_to_string(w.program("old"))? != "a program" {
            bail!("half a program would be copied");
        }
        // An update puts a file whole.
        w.write("programs-new/program", "a program");
        let start = format!("{:?}", std::time::SystemTime::now());
        w.gone("stopped-new");
        w.write("unit-new", &start);
        if w.has("nobody-starts") {
            return Ok(());
        }
        w.wait("a start", || w.read("runs-new") == Some(start.clone()))
    }
    fn stop_new(&mut self) -> Result<()> {
        self.stop("new")
    }
    fn off(&mut self) -> Result<()> {
        self.stop("new")?;
        self.0.gone("unit-new");
        let _ = fs::remove_file(self.0.program("new"));
        Ok(())
    }
    fn new_there(&self) -> bool {
        self.0.has("unit-new")
    }
    fn old_there(&self) -> bool {
        self.0.has("unit-old")
    }

    fn rest(&mut self) -> Result<(), String> {
        self.0.gone("app");
        Ok(())
    }
    fn words_back(&mut self) -> Result<()> {
        fs::write(self.0.folder().join("words"), "old")?;
        Ok(())
    }
    fn lock(&mut self) -> io::Result<Option<File>> {
        crate::os::try_lock_exclusive(&self.0.folder().join("agent.lock"))
    }
    fn link(&mut self, to: &Path, at: &Path) -> io::Result<()> {
        std::os::unix::fs::symlink(to, at)
    }
    fn clean(&mut self) -> Result<()> {
        if !self.0.program("new").exists() {
            bail!("there is nothing to go to");
        }
        self.stop("old")?;
        self.0.gone("unit-old");
        let _ = fs::remove_file(self.0.program("old"));
        Ok(())
    }
}

/// The work of whoever has it: with the key, the lock, and alone.
fn work(w: &World, who: &str) -> (File, File) {
    let end = Instant::now() + Duration::from_secs(10);
    let lock = loop {
        match Pretend(w.clone()).lock() {
            Ok(Some(l)) => break l,
            _ if Instant::now() > end => std::process::exit(3),
            _ => std::thread::sleep(Duration::from_millis(3)),
        }
    };
    // A second lock that never moves, to see what the first is to prevent.
    let Some(alone) = crate::os::try_lock_exclusive(&w.at("alone")).unwrap() else {
        w.bad(&format!("{who} works beside another"));
        std::process::exit(3);
    };
    let data = w.folder();
    if fs::read_to_string(data.join("identity.key"))
        .ok()
        .as_deref()
        != Some(KEY)
    {
        w.bad(&format!("{who} works without the key"));
    }
    let words = fs::read_to_string(data.join("words")).unwrap_or_default();
    if who == "old" && words != "old" {
        w.bad("the old one reads words it does not know");
    }
    fs::write(data.join("words"), who).unwrap();
    // The other's apps are to be stopped before the data goes to this one.
    if who == "new" && w.read("app").is_some_and(|by| by == "old") {
        w.bad("an app ran on in a folder that moved");
    }
    w.write("app", who);
    w.write("works", who);
    (lock, alone)
}

/// The other processes of the tests below: `old` and `new`, in the pretend
/// computer they are told.
#[test]
#[ignore = "run by the_power_may_go_at_any_step_of_a_move"]
fn a_process_of_the_computer() {
    let w = World(std::env::var("MOVE_WORLD").unwrap().into());
    let cut = std::env::var("MOVE_CUT").unwrap().parse().unwrap();
    CUT_AT.store(cut, Ordering::Relaxed);
    let mut m = w.mover(Shutdown::new());
    let forever = || loop {
        std::thread::sleep(Duration::from_secs(1));
    };
    match std::env::var("MOVE_AS").unwrap().as_str() {
        "old" => {
            assert_eq!(m.old_turn(), Turn::Work);
            let _held = work(&w, "old");
            m.tidy();
            let tried = m.record().is_some_and(|r| r.tries >= TRIES);
            if !tried && m.begin(crate::VERSION, false).is_ok() {
                std::process::exit(3);
            }
            forever()
        }
        "new" => {
            assert_eq!(m.new_turn(), Turn::Work);
            let _held = work(&w, "new");
            while !m.over() {
                if !w.has("new-is-broken") {
                    m.works();
                }
                std::thread::sleep(Duration::from_millis(3));
            }
            m.finish().unwrap();
            forever()
        }
        other => panic!("{other}"),
    }
}

/// The service manager, for one life of the computer after another.
struct Computer {
    w: World,
    running: Vec<(&'static str, String, Child)>,
    starts: [usize; 2],
}

impl Computer {
    fn child(&self, who: &str, cut: usize) -> Child {
        let log = File::options()
            .create(true)
            .append(true)
            .open(self.w.at("log"))
            .unwrap();
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("node::moving::tests::a_process_of_the_computer")
            .env("MOVE_WORLD", &self.w.0)
            .env("MOVE_AS", who)
            .env("MOVE_CUT", cut.to_string())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .unwrap()
    }

    fn all_off(&mut self) {
        for (who, _, mut child) in self.running.drain(..) {
            let _ = child.kill();
            let _ = child.wait();
            self.w.gone(&format!("runs-{who}"));
        }
    }

    /// Its start, when it is there and nobody stopped it.
    fn wanted(&self, who: &str) -> Option<String> {
        self.w
            .read(&format!("unit-{who}"))
            .filter(|_| !self.w.has(&format!("stopped-{who}")))
    }

    /// One look at everything. True when a process met its cut.
    fn look(&mut self, cut: Option<Cut>) -> bool {
        for (i, who) in ["old", "new"].into_iter().enumerate() {
            let wanted = self.wanted(who);
            if let Some(at) = self.running.iter().position(|r| r.0 == who) {
                let (_, start, child) = &mut self.running[at];
                let ended = child.try_wait().unwrap();
                if ended.is_some_and(|s| s.signal() == Some(libc::SIGABRT)) {
                    return true;
                }
                if ended.is_none() && wanted.as_ref() == Some(start) {
                    continue;
                }
                let _ = child.kill();
                let _ = child.wait();
                self.running.remove(at);
                self.w.gone(&format!("runs-{who}"));
            }
            if let Some(start) = wanted {
                // Said first, then asked again: a stop that came in between sees it
                // and waits, or is seen here. A real one does one at a time.
                self.w.write(&format!("runs-{who}"), &start);
                if self.wanted(who).as_ref() != Some(&start) {
                    self.w.gone(&format!("runs-{who}"));
                    continue;
                }
                self.starts[i] += 1;
                let cut = cut.filter(|c| c.who == who && c.start == self.starts[i]);
                let child = self.child(who, cut.map_or(0, |c| c.at));
                self.running.push((who, start, child));
            }
        }
        false
    }
}

/// The power goes at the `at`-th place that the `start`-th process of `who` passes.
#[derive(Clone, Copy, Debug)]
struct Cut {
    who: &'static str,
    start: usize,
    at: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Case {
    mac: bool,
    pc: bool,
    broken: bool,
}

/// One computer from its first start until it rests, the power cut once on the
/// way. Whether it was.
fn a_life(case: Case, cut: Option<Cut>) -> bool {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("uru-move-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let w = World(dir.clone());
    // The new program's folder is not there: whoever begins makes it.
    for d in ["data-old", "programs-old"] {
        fs::create_dir_all(w.at(d)).unwrap();
    }
    for (flag, on) in [
        ("a-mac", case.mac),
        ("a-pc", case.pc),
        ("new-is-broken", case.broken),
    ] {
        if on {
            w.write(flag, "");
        }
    }
    for (name, text) in [
        ("identity.key", KEY),
        ("place", PLACE),
        ("words", "old"),
        ("agent.lock", ""),
    ] {
        fs::write(w.at("data-old").join(name), text).unwrap();
    }
    fs::write(w.program("old"), "a program").unwrap();
    w.write("alone", "");
    w.write("unit-old", "first");
    let mut c = Computer {
        w: w.clone(),
        running: vec![],
        starts: [0; 2],
    };
    let what = format!("{case:?}, {cut:?}");
    let fail = |c: &mut Computer, why: &str| {
        c.all_off();
        let log = w.read("log").unwrap_or_default();
        panic!("{what}: {why}\n{log}\nthe computer is in {}", dir.display());
    };
    let mut was_cut = false;
    let end = Instant::now() + Duration::from_secs(90);
    loop {
        if c.look(cut) {
            was_cut = true;
            c.all_off();
            for name in ["app", "works", "stopped-old", "stopped-new"] {
                w.gone(name);
            }
            // Whatever starts now has a key and a program, and there is one.
            let keyed = w.folder().join("identity.key");
            if fs::read_to_string(keyed).ok().as_deref() != Some(KEY) {
                fail(&mut c, "no key after the cut");
            }
            let starts = |who: &str| w.has(&format!("unit-{who}")) && w.program(who).exists();
            if !starts("old") && !starts("new") {
                fail(&mut c, "nothing would start");
            }
        }
        if let Some(why) = w.read("bad") {
            fail(&mut c, &why);
        }
        let works = w.read("works");
        let rests = match (case.broken, w.record()) {
            (false, None) => works.as_deref() == Some("new") && !w.has("unit-old"),
            (true, Some(r)) => {
                r.step == Step::Gone && r.tries >= TRIES && works.as_deref() == Some("old")
            }
            _ => false,
        };
        if rests {
            break;
        }
        if Instant::now() > end {
            let now = format!("it never came to rest: {works:?}, {:?}", w.record());
            fail(&mut c, &now);
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    let who = if case.broken { "old" } else { "new" };
    let other = if case.broken { "new" } else { "old" };
    let runs: Vec<_> = c.running.iter().map(|r| r.0).collect();
    c.all_off();
    let link = fs::read_link(w.at("data-old")).ok();
    let kept = |name: &str| fs::read_to_string(w.at("data-old").join(name)).ok();
    for (is, so) in [
        ("one service", runs == [who]),
        ("the app", w.has("app")),
        (
            "the other is gone",
            !w.has(&format!("unit-{other}")) && !w.program(other).exists(),
        ),
        ("its program", w.program(who).exists()),
        (
            "the key, by the old place too",
            kept("identity.key").as_deref() == Some(KEY),
        ),
        ("its place", kept("place").as_deref() == Some(PLACE)),
        ("the link", case.broken || link == Some(w.at("data-new"))),
        (
            "one folder",
            link.is_some() != w.at("data-old").symlink_metadata().unwrap().is_dir(),
        ),
        ("no answer left", !w.has("programs-new/answer.json")),
    ] {
        if !so {
            fail(&mut c, &format!("not so: {is}"));
        }
    }
    let _ = fs::remove_dir_all(&dir);
    was_cut
}

/// The power cut at each place any process passes, until none is left. How many.
fn cut_everywhere(case: Case) -> usize {
    a_life(case, None);
    let cuts = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for who in ["old", "new"] {
            for start in 1..=3 {
                let cuts = &cuts;
                s.spawn(move || {
                    for at in 1.. {
                        if !a_life(case, Some(Cut { who, start, at })) {
                            break;
                        }
                        cuts.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        }
    });
    let n = cuts.into_inner();
    println!("{case:?}: {n} cuts");
    n
}

#[test]
fn the_power_may_go_at_any_step_of_a_move() {
    let n = cut_everywhere(Case::default());
    assert!(n >= 25, "only {n} cuts were met");
}

#[test]
fn a_mac_whose_program_is_in_its_data_moves_too() {
    let mac = Case {
        mac: true,
        ..Case::default()
    };
    assert!(cut_everywhere(mac) >= 25);
}

#[test]
fn a_pc_lets_go_of_the_lock_before_the_folder_moves() {
    let pc = Case {
        pc: true,
        ..Case::default()
    };
    assert!(cut_everywhere(pc) >= 25);
}

#[test]
fn a_new_one_that_does_not_work_leaves_the_old_one() {
    let broken = Case {
        broken: true,
        ..Case::default()
    };
    assert!(cut_everywhere(broken) >= 40);
}

#[test]
fn a_try_that_failed_rests_an_hour_and_three_are_enough() {
    let r = Record {
        step: Step::Gone,
        version: crate::VERSION.into(),
        tries: 1,
        at: 10_000,
        begun: false,
        home: true,
        why: None,
    };
    let of = |r: &Record, now| super::rest_of(Some(r), now);
    assert_eq!(super::rest_of(None, 0), Some(Duration::ZERO));
    assert_eq!(of(&r, 10_600), Some(Duration::from_secs(3000)));
    assert_eq!(of(&r, 13_600), Some(Duration::ZERO));
    // A clock that went back.
    assert_eq!(of(&r, 0), Some(Duration::from_secs(3600)));
    let tired = Record {
        tries: TRIES,
        ..r.clone()
    };
    assert_eq!(of(&tired, 99_999), None);
    let another = Record {
        version: "0.0.1".into(),
        ..tired
    };
    assert_eq!(of(&another, 0), Some(Duration::ZERO));
}

#[test]
fn the_folder_with_the_key_is_the_folder() {
    let dir = std::env::temp_dir().join(format!("uru-one-folder-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let (old, new) = (dir.join("old"), dir.join("new"));
    let one = || the_folder(old.clone(), new.clone());
    fs::create_dir_all(&old).unwrap();
    assert_eq!(one(), old);
    // One somebody made does not hide the one with the key.
    fs::create_dir_all(&new).unwrap();
    fs::write(old.join("identity.key"), KEY).unwrap();
    assert_eq!(one(), old);
    fs::write(new.join("identity.key"), KEY).unwrap();
    assert_eq!(one(), new);
    fs::remove_dir_all(&old).unwrap();
    assert_eq!(one(), new);
    // A link that leads nowhere is no folder.
    fs::remove_dir_all(&new).unwrap();
    std::os::unix::fs::symlink(&new, &new).unwrap();
    fs::create_dir_all(&old).unwrap();
    assert_eq!(one(), old);
    fs::remove_dir_all(&dir).unwrap();
}

/// What the new one's turn comes to, with `so` done to the computer first and
/// `then` once it was seen to wait.
fn turn_of_the_new(step: Option<Step>, so: impl Fn(&World), then: impl Fn(&World)) -> [bool; 2] {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("uru-new-turn-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let w = World(dir.clone());
    for d in ["data-new", "programs-new"] {
        fs::create_dir_all(w.at(d)).unwrap();
    }
    if let Some(step) = step {
        let r = Record {
            step,
            version: crate::VERSION.into(),
            tries: 0,
            at: 0,
            begun: false,
            home: false,
            why: None,
        };
        let text = serde_json::to_string(&r).unwrap();
        fs::write(w.at("programs-new/move.json"), text).unwrap();
        assert_eq!(w.record().map(|r| r.step), Some(step));
    }
    so(&w);
    let stop = Shutdown::new();
    let turn = {
        let (w, stop) = (w.clone(), stop.clone());
        std::thread::spawn(move || w.mover(stop).new_turn())
    };
    std::thread::sleep(Duration::from_millis(300));
    let at_once = turn.is_finished();
    then(&w);
    let end = Instant::now() + Duration::from_secs(10);
    while !turn.is_finished() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(3));
    }
    stop.stop();
    let works = turn.join().unwrap() == Turn::Work;
    fs::remove_dir_all(&dir).unwrap();
    [at_once, works]
}

#[test]
fn the_new_one_does_not_work_beside_a_holder_of_the_lock() {
    for step in [Step::Handed, Step::Over] {
        let held = std::cell::RefCell::new(None);
        let hold = |w: &World| {
            let lock = Pretend(w.clone()).lock().unwrap();
            assert!(lock.is_some());
            held.replace(lock);
        };
        let let_go = |_: &World| drop(held.take());
        assert_eq!(
            turn_of_the_new(Some(step), hold, let_go),
            [false, true],
            "{step:?}"
        );
    }
}

#[test]
fn the_new_one_waits_while_the_old_service_is_there_and_nothing_was_handed_over() {
    let there = |w: &World| w.write("unit-old", "first");
    let gone = |w: &World| w.gone("unit-old");
    assert_eq!(turn_of_the_new(None, there, gone), [false, true]);
    for step in [Step::Wait, Step::Handing, Step::Back, Step::Gone] {
        assert_eq!(
            turn_of_the_new(Some(step), there, |_| ()),
            [false, false],
            "{step:?}"
        );
    }
}
