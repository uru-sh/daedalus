//! The power goes, at each step of the computer and of the home.

use super::*;

/// Whether the process is gone by itself.
fn cut(side: &mut Side) -> bool {
    side.child.try_wait().unwrap().is_some()
}

/// Runs `case` with the power going at step 0, 1, 2… until one is past the
/// end, some at a time.
fn at_every_step(case: impl Fn(usize) -> bool + Sync) {
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(usize::MAX));
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::SeqCst);
                if n > done.load(Ordering::SeqCst) {
                    return;
                }
                if !case(n) {
                    done.fetch_min(n, Ordering::SeqCst);
                }
            });
        }
    });
    let steps = done.load(Ordering::SeqCst);
    assert!(steps > 8, "only {steps} steps");
    println!("{steps} steps");
}

/// The computer's power goes at each step of a start, and of a removal.
#[test]
fn a_computer_cut_at_any_step_ends_with_the_app_there_once_or_gone() {
    at_every_step(|n| {
        let world = World::new("cut-node");
        let a = one();
        let mut home = world.home();
        home.tell(&format!("known {}", on(&a, "studio")));
        let apps = world.dir.join("a/containers");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("on"), "").unwrap();
        // Its first look at an empty machine has steps of its own.
        let started =
            |n: usize| world.process("node", "a", &a, &world.at(), &[("STEP", &n.to_string())]);
        home.tell(&format!("put notes {}", on(&a, "studio")));
        let mut node = started(n);
        let until = Instant::now() + Duration::from_secs(60);
        let mut fell = false;
        while !home.is("placed", RUNS) {
            assert!(Instant::now() < until, "step {n}: {:?}", home.all("placed"));
            if !fell && cut(&mut node) {
                fell = true;
                node = world.node("a", &a, &world.at());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        has(&node, APPS, "runs daedalus-notes.db", 10);
        has(&node, APPS, &kept("notes"), 5);
        node.kill();

        // And its way off, with what it kept.
        home.tell("delete notes");
        has(&home, "placed", "notes Leaving", 5);
        let mut node = started(n);
        let mut fell_again = false;
        let until = Instant::now() + Duration::from_secs(60);
        while !home.is("placed", "") {
            assert!(Instant::now() < until, "step {n}: {:?}", home.all("placed"));
            if !fell_again && cut(&mut node) {
                fell_again = true;
                node = world.node("a", &a, &world.at());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        ends_with(&node, APPS, "runs  folders  secrets  made 1", 10);
        fell || fell_again
    });
}

/// The home's power goes at each step: before the choice is kept, before and
/// after it is said, before and after the answer.
#[test]
fn a_home_cut_at_any_step_starts_it_once() {
    at_every_step(|n| {
        let world = World::new("cut-home");
        let a = one();
        let mut home = world.home();
        home.tell(&format!("known {}", on(&a, "studio")));
        let mut node = world.node("a", &a, &world.at());
        node.tell("apps_on -");
        node.wait("way", "direct", 30);
        home.kill();
        let mut home = world.home_with(&[("STEP", &n.to_string())]);
        let mut fell = false;
        for (tell, ends) in [
            (format!("put notes {}", on(&a, "studio")), RUNS),
            ("delete notes".to_string(), ""),
        ] {
            let until = Instant::now() + Duration::from_secs(60);
            let _ = writeln!(home.tell, "{tell}");
            let mut kept = false;
            while !(home.is("placed", ends) && kept) {
                assert!(Instant::now() < until, "step {n}: {:?}", home.all("placed"));
                kept |= home.all(tell.split(' ').next().unwrap()).len() == 1;
                if cut(&mut home) {
                    assert!(!fell, "it fell twice");
                    fell = true;
                    // A person who saw no answer chooses again; one that was
                    // kept needs nobody.
                    home = world.home();
                    let said = std::fs::read_to_string(world.dir.join("home/placed.json"));
                    let said = said.unwrap_or_default();
                    let there = match ends {
                        "" => !said.contains("\"delete\":true") && said.contains("notes"),
                        _ => !said.contains("notes"),
                    };
                    kept = !there;
                    if there {
                        home.tell(&tell);
                    }
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let says = match ends {
                "" => "runs  folders  secrets  made 1".into(),
                // Never twice, whatever the home did not hear.
                _ => up("notes", 1),
            };
            node.wait(APPS, &says, 10);
            // It moved once, whatever was said twice.
            lives(&world, &a, 2);
        }
        fell
    });
}
