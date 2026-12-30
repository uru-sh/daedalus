//! `way-in …`: the way in from the internet (node/way_in/), by hand.
//! What it is told is written down, and the service does it.

use std::io::Read;

use anyhow::{anyhow, bail, Result};
use daedalus_agent::core::config;
use daedalus_agent::node::way_in::{gone, keep, report};
use zeroize::Zeroizing;

pub fn run(args: &[String]) -> Result<()> {
    config::load_or_default()?;
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        // The key comes by standard input: a command line is no secret.
        ["start", tunnel] => {
            let mut key = Zeroizing::new(String::new());
            std::io::stdin().read_to_string(&mut key)?;
            keep(tunnel, key.trim()).map_err(|e| anyhow!(e))?;
        }
        ["remove"] => gone().map_err(|e| anyhow!(e))?,
        ["status"] => match report()? {
            None => println!("no address on the internet leads to this computer"),
            Some(r) => {
                println!("{}", r.said);
                println!("version: {}", r.version.as_deref().unwrap_or("none runs"));
                if !r.walled {
                    println!("walled: no. Whoever holds the Cloudflare account could reach your home network through it");
                }
            }
        },
        _ => bail!("usage: way-in start TUNNEL-ID (its key on standard input) | status | remove"),
    }
    Ok(())
}
