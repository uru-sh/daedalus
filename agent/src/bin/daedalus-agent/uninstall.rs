//! `uninstall`: what a person is asked before this computer lets go of its home (remove/).

use super::*;

/// `uninstall [keep-data|everything] [--sure]` (remove/).
pub(super) fn uninstall(args: &[String]) -> Result<()> {
    use daedalus_agent::remove::{self, Choice};
    let usage = format!(
        "usage: {} uninstall [keep-data | everything] [--sure]",
        me()
    );
    config::refuse_env_override("uninstall")?;
    if remove::of_the_system() {
        bail!("this computer's configuration installs Daedalus, so it is removed there and not by this command");
    }
    // A file that cannot be read is what this command is for, too.
    if config::load_for_user().is_ok() {
        role().allow_install("uninstall")?;
    }
    let mut words: Vec<&str> = args.iter().map(String::as_str).collect();
    let sure = words.last() == Some(&"--sure");
    if sure {
        words.pop();
    }
    let said = match words[..] {
        [] => None,
        [word] => Some(Choice::parse(word).with_context(|| usage.clone())?),
        _ => bail!(usage),
    };
    let before = remove::preview(None);
    let choice = match (said, before.began) {
        (Some(c), _) if sure => c,
        // It was said twice then.
        (None, Some(c)) => c,
        (Some(c), Some(b)) if b == c => c,
        _ if sure => bail!(usage),
        (said, _) => {
            print!("{}", remove::words(&before));
            match remove::ask(said)? {
                Some(c) => c,
                None => {
                    println!("Nothing was removed.");
                    return Ok(());
                }
            }
        }
    };
    let out = remove::run(choice)?;
    remove::say(&remove::ended(choice, &before, &out)?);
    Ok(())
}
