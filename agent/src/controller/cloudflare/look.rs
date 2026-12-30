//! `cloudflare look`: what a change would do to an account as it is now. It
//! runs the plan of a real change and stops there.

use std::collections::BTreeSet;
use std::io::Read;

use anyhow::{bail, ensure, Context, Result};
use daedalus_queries::cloudflare::{hex_id, tunnel_id};
use zeroize::Zeroizing;

use super::plan::Want;
use super::{Cloudflare, Key};

/// The key comes on standard input: an argument is there for everybody to see.
pub fn run(args: &[String]) -> Result<()> {
    let ["look", account, tunnel, file] = args.iter().map(String::as_str).collect::<Vec<_>>()[..]
    else {
        bail!("usage: cloudflare look ACCOUNT TUNNEL NAMES-FILE < the access key");
    };
    ensure!(hex_id(account), "{account} is not the ID of an account");
    ensure!(tunnel_id(tunnel), "{tunnel} is not the ID of a tunnel");
    let names = std::fs::read_to_string(file).with_context(|| format!("reading {file}"))?;
    let names = names_of(&names);
    // No name at all means "take all of it away", which nobody asks by mistake.
    ensure!(!names.is_empty(), "{file} has no names in it");
    let mut key = Zeroizing::new(String::new());
    std::io::stdin().take(4096).read_to_string(&mut key)?;
    let key = Key::pasted(&key).map_err(anyhow::Error::msg)?;
    let want = Want {
        account,
        computer: "this-computer",
        tunnel: Some(tunnel),
        names: &names,
    };
    let (says, nothing) = look(&Cloudflare::with(key), &want)?;
    print!("{says}");
    std::process::exit(i32::from(!nothing))
}

fn names_of(text: &str) -> BTreeSet<String> {
    let lines = text.lines().map(|l| l.trim().to_lowercase());
    lines.filter(|l| !l.is_empty()).collect()
}

/// In words, and whether it is nothing.
pub(super) fn look(at: &Cloudflare, want: &Want) -> Result<(String, bool)> {
    let plan = at.plan(want)?;
    let mut says = String::new();
    for step in &plan.steps {
        says += &format!("would {step}\n");
    }
    for left in &plan.left {
        says += &format!("would leave {}: {}\n", left.name, left.why);
    }
    let nothing = says.is_empty();
    if nothing {
        let many = want.names.len();
        says = format!("Nothing would change. {many} names lead to the tunnel already.\n");
    }
    Ok((says, nothing))
}
