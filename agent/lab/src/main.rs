//! A lab for the line: two computers of one home behind routers of the usual
//! kinds, and our own relay, each a process in a network of its own.
//!
//!   lab run <set>...             what `cases` knows; fails when a limit is broken
//!   lab relay|answer|dial|keeps|phone <dir>  the processes it starts
//!
//! The line is the engine's own code. A process each, because the line keeps
//! one runtime for its process, and because a process can be put to sleep.

mod cases;
#[cfg(not(feature = "older"))]
mod home;
mod peer;
mod phone;
mod record;
mod run;
mod wire;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if args.first() == Some(&"run") {
        // Before any thread is there.
        patchbay::init_userns()?;
        return run::run(&args[1..]);
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    match args[..] {
        ["relay", dir] => peer::relay(dir.as_ref(), peer::RELAYS[0]),
        ["relay2", dir] => peer::relay(dir.as_ref(), peer::RELAYS[1]),
        ["answer", dir] => peer::answer(dir.as_ref()),
        ["dial", dir] => peer::dial(dir.as_ref(), "node"),
        ["dial2", dir] => peer::dial(dir.as_ref(), "second"),
        #[cfg(not(feature = "older"))]
        ["keeps", dir] => home::home(dir.as_ref()),
        ["phone", dir] => phone::phone(dir.as_ref()),
        ["speaks"] => Ok(println!("{}", wire::SPEAKS)),
        ["record", to] => record::record(to.as_ref()),
        _ => anyhow::bail!("lab run <set>..."),
    }
}
