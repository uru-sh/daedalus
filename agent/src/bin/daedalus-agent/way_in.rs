//! `way-in …`: the way in from the internet (node/way_in/), by hand.
//! What it is told is written down, and the service does it.

use std::io::Read;

use anyhow::{anyhow, bail, Result};
use daedalus_agent::core::config;
use daedalus_agent::node::way_in::{gone, keep, keep_untried, report};
use daedalus_agent::os::way_in::Wall;
use zeroize::Zeroizing;

/// The person says with it that they know the wall was not seen to hold on
/// such a computer, and are here to look.
const UNTRIED: &str = "--untried";

pub fn run(args: &[String]) -> Result<()> {
    config::load_or_default()?;
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        // The key comes by standard input: a command line is no secret.
        ["start", tunnel] => start(tunnel, keep)?,
        ["start", tunnel, UNTRIED] => start(tunnel, keep_untried)?,
        ["remove"] => gone().map_err(|e| anyhow!(e))?,
        ["status"] => match report()? {
            None => println!("no address on the internet leads to this computer"),
            Some(r) => {
                println!("{}", r.said);
                println!("version: {}", r.version.as_deref().unwrap_or("none runs"));
                println!("wall: {}", wall(r.wall));
            }
        },
        _ => bail!("usage: way-in start TUNNEL-ID (its key on standard input) | status | remove"),
    }
    Ok(())
}

fn start(tunnel: &str, keep: fn(&str, &str) -> Result<(), String>) -> Result<()> {
    let mut key = Zeroizing::new(String::new());
    std::io::stdin().read_to_string(&mut key)?;
    keep(tunnel, key.trim()).map_err(|e| anyhow!(e))
}

fn wall(wall: Wall) -> &'static str {
    match wall {
        Wall::Whole => "it reaches Cloudflare and sites behind it, and nothing in your home",
        Wall::Ports => {
            "by port only. Whoever holds the Cloudflare account can reach a device in your home \
             that listens on port 7844, and your home's name server. Nothing else in it"
        }
        Wall::None => {
            "none. Whoever holds the Cloudflare account can reach everything in your home"
        }
    }
}
