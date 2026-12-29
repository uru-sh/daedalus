//! A phone: the core of the app (`link::light`), and a person who opens an app of
//! their home four times a second.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use anyhow::{ensure, Result};
use serde_json::json;

use crate::peer::{count, in_the_clear, key, say, unix_ms, var, PORT};
use crate::wire::Phone;

const EVERY: Duration = Duration::from_millis(250);
/// iOS takes the sockets of an app that did not run for so long.
const SUSPENDED: Duration = Duration::from_secs(3);

/// It starts on the network of its home. With `LAB_IDLE` nobody opens anything, and
/// after `LAB_SETTLES` seconds it is counted what it sends.
pub fn phone(dir: &Path) -> Result<()> {
    let id = key(dir, "node")?;
    let pin = daedalus_core::identity::digest(&key(dir, "home")?.public_key().to_bytes());
    let began = Instant::now();
    while !dir.join("home.ready").exists() {
        ensure!(began.elapsed() < Duration::from_secs(35), "no home");
        sleep(EVERY);
    }
    in_the_clear();
    let address = format!("{}:{PORT}", std::fs::read_to_string(dir.join("home.ip"))?);
    let mut phone = Phone::starts(&id, &address, pin, "")?;
    std::fs::write(dir.join("node.calling"), unix_ms().to_string())?;

    let idle: u64 = var("LAB_IDLE", 0);
    if idle > 0 {
        sleep(Duration::from_secs(var("LAB_SETTLES", 25)));
        count(idle);
        say("end", json!(phone.way()));
        phone.ends();
        return Ok(());
    }
    let pings = Arc::new(Mutex::new(std::fs::File::create(dir.join("node.pings"))?));
    let until = Instant::now() + Duration::from_secs(var("LAB_SECS", 30));
    let (mut way, mut looked) = (String::new(), Instant::now());
    while Instant::now() < until {
        if looked.elapsed() > SUSPENDED {
            // As the app does when it is seen again.
            phone = Phone::starts(&id, &address, pin, &phone.ends())?;
        }
        looked = Instant::now();
        if way != phone.way() {
            way = phone.way();
            say("goes", json!(way));
        }
        let (opens, pings, sent) = (phone.opens(), pings.clone(), unix_ms());
        spawn(move || {
            let at = match opens() {
                Ok(()) => unix_ms().to_string(),
                Err(_) => "-".into(),
            };
            let _ = writeln!(pings.lock().unwrap(), "{sent} {at}");
        });
        sleep(EVERY);
    }
    sleep(Duration::from_secs(1));
    say("end", json!(phone.way()));
    phone.ends();
    Ok(())
}
