//! The addresses on the internet, for their page (Daedalus 1.0 card 10.8):
//! what each app has, the sign-in with Cloudflare, and what a person does with
//! them. The order of a change is in controller/address.rs; how the home is
//! asked, in address/reach.rs.
//!
//! **Opening an app and making a new key are not among the operations**: they ask
//! for a passkey or the password again, so their doors are with the sign-in
//! (access/address.rs). No assistant is offered any of this.
//!
//! The key of an app is in two answers alone, to an owner who asked for it. It is
//! in no log and no journal.

mod reach;

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::operations::{ignored, input, output, Context, Handler, OpError, Reply};
use crate::address::Ask;
use crate::controller::address::{self as kept, Addresses, NoAnswer, Reach, Seen, Show, SignedIn};
use crate::controller::cloudflare::sign_in::Client;
use crate::controller::home::apps::for_an_address;
use crate::controller::homes::FIRST;
use crate::list::Is;
use crate::node::front::public::{HEADER, IN_CLEAR};
use crate::node::way_in::{Report, State};

pub(in crate::service) use reach::start;

type Boxed<'a> = Pin<Box<dyn Future<Output = Reply> + Send + 'a>>;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressPage {
    /// A sign-in with Cloudflare can be begun here at all.
    offered: bool,
    /// Why nothing can be changed: what is kept cannot be read.
    broken: Option<String>,
    sign_in: AddressSignIn,
    /// Every app that could have an address, or has one.
    apps: Vec<AddressApp>,
    /// Names that are closed, and that Cloudflare still has.
    left: Vec<AddressLeft>,
    job: Option<AddressJob>,
    /// What a program sends the key in.
    header: String,
    /// To be said beside each address.
    in_clear: String,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressSignIn {
    is: AddressSigned,
    /// The page at Cloudflare, while it is waited for.
    page: Option<String>,
    /// Why the last one came to nothing.
    error: Option<String>,
    /// One of before may still be open there.
    may_be_open: Option<String>,
    domains: Vec<AddressDomain>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum AddressSigned {
    Out,
    Going,
    In,
    /// A change uses it.
    Used,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressDomain {
    name: String,
    /// The account it is in, as the person knows it.
    account: String,
    /// Cloudflare answers for it. Before that a name there leads nowhere.
    answers: bool,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressApp {
    app: String,
    name: String,
    /// The computer's ID and its name.
    computer: String,
    computer_name: String,
    runs: bool,
    /// Why it cannot have an address there now.
    cannot: Option<String>,
    /// Part of that home stays open to whoever holds the Cloudflare account.
    by_port: bool,
    /// Where it opens on the home network, while it does.
    at_home: Option<String>,
    address: Option<AddressOpen>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressOpen {
    /// With `https://`.
    address: String,
    /// Else its making was cut off, and it is closed.
    open: bool,
    /// When somebody with the key came last, in seconds.
    #[cfg_attr(test, ts(type = "number | null"))]
    last: Option<u64>,
    /// Why it does not answer now.
    problem: Option<String>,
    /// It has to be made again, with a sign-in.
    again: bool,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressLeft {
    name: String,
    app: String,
    computer: String,
    account: String,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddressJob {
    /// None: names are taken away at Cloudflare.
    app: Option<String>,
    computer: String,
    step: AddressStep,
    over: bool,
    error: Option<String>,
    /// The name is used by something else. Nothing was begun.
    taken: bool,
    /// This home is a copy, and its first one may still live. What it would lose.
    copy: Option<Vec<String>>,
}

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum AddressStep {
    Ready,
    Tunnel,
    Name,
    Outside,
    Removing,
}

/// An app as the home has it now.
struct App {
    name: String,
    computer: String,
    runs: bool,
}

/// The apps that could be open to whoever brings their key, where each is.
fn apps(reach: &reach::Real) -> Result<BTreeMap<String, App>, String> {
    reach.with(|registry, places| {
        let mut all = BTreeMap::new();
        if reach.is_own() {
            for (app, (is, _, _)) in places.owns()? {
                let Some((name, true)) = for_an_address(&app) else {
                    continue;
                };
                let its = App {
                    name: name.into(),
                    computer: FIRST.into(),
                    runs: is == Is::Runs,
                };
                all.insert(app, its);
            }
        }
        let rows = places.all(registry)?.into_iter();
        let rows: Vec<_> = rows
            .filter(|p| !matches!(p.is, Is::Off | Is::Leaving))
            .collect();
        // What it says of an app is read only where there is one to ask of.
        let placing = (!rows.is_empty())
            .then(|| super::placing::placing_now(&Context::configured(), places))
            .flatten();
        for p in rows {
            let entry = placing.as_ref().and_then(|all| all.apps.get(&p.app));
            if entry.is_some_and(|e| e.opens_by_a_key()) {
                let its = App {
                    name: p.name,
                    computer: p.computer,
                    runs: p.is == Is::Runs,
                };
                all.insert(p.app, its);
            }
        }
        Ok(all)
    })
}

/// Why an address that is open does not answer.
fn problem(computer: &str, seen: &Seen) -> Option<String> {
    if seen.old {
        return Some(NoAnswer::Old.says(computer));
    }
    if !seen.reached {
        return Some(format!(
            "{computer} cannot be reached now. Its address answers again when it is back."
        ));
    }
    if seen.needs_key {
        return Some(format!(
            "{computer} lost the key of its tunnel. Show the app on the internet again."
        ));
    }
    let well = |way: &&Report| {
        matches!(
            way.state,
            State::Starting | State::Connected | State::Answering
        )
    };
    let way = seen.way.as_ref().filter(|way| !well(way));
    way.map(|way| kept::sentence(&way.said))
}

fn page(reach: &dyn Reach, mut known: BTreeMap<String, App>, all: &Addresses) -> AddressPage {
    let (rows, ways, broken) = match all.all() {
        Ok((rows, ways)) => (rows, ways, None),
        Err(why) => (BTreeMap::new(), BTreeMap::new(), Some(why)),
    };
    // One that left its computer keeps its line until it is closed there.
    for (app, row) in &rows {
        known.entry(app.clone()).or_insert_with(|| App {
            name: for_an_address(app).map_or(app.as_str(), |(n, _)| n).into(),
            computer: row.computer.clone(),
            runs: false,
        });
    }
    let apps = known.into_iter().map(|(app, its)| {
        let row = rows.get(&app).filter(|r| r.computer == its.computer);
        let seen = all.seen(&its.computer);
        let computer_name = all.called(reach, &its.computer);
        let here = seen.apps.iter().find(|h| h.app == app);
        let address = row.map(|row| {
            let open = row.is == kept::Is::Open;
            AddressOpen {
                address: format!("https://{}", row.name),
                open,
                last: here.and_then(|h| h.last),
                problem: open.then(|| problem(&computer_name, &seen)).flatten(),
                again: !open || seen.needs_key,
            }
        });
        let cannot = match (seen.reached, seen.old) {
            (_, true) => Some(NoAnswer::Old.says(&computer_name)),
            (false, _) => Some(NoAnswer::Away.says(&computer_name)),
            _ => seen.cannot.as_deref().map(kept::sentence),
        };
        AddressApp {
            runs: its.runs,
            cannot,
            by_port: seen.by_port,
            at_home: here.and_then(|h| h.at_home.clone()),
            address,
            name: its.name,
            computer: its.computer,
            computer_name,
            app,
        }
    });
    let (signed, error, may_be_open) = all.sign.stands();
    let mut sign_in = AddressSignIn {
        is: AddressSigned::Out,
        page: None,
        error,
        may_be_open,
        domains: Vec::new(),
    };
    match signed {
        SignedIn::Out => {}
        SignedIn::Used => sign_in.is = AddressSigned::Used,
        SignedIn::Going { page } => {
            (sign_in.is, sign_in.page) = (AddressSigned::Going, Some(page));
        }
        SignedIn::In(allowed) => {
            sign_in.is = AddressSigned::In;
            let of = allowed.domains.into_iter().map(|d| AddressDomain {
                account: match d.account_name.is_empty() {
                    true => d.account,
                    false => d.account_name,
                },
                name: d.name,
                answers: d.answers,
            });
            sign_in.domains = of.collect();
        }
    }
    let left = ways.iter().flat_map(|(computer, way)| {
        way.left.iter().map(|(name, l)| AddressLeft {
            name: name.clone(),
            app: l.app.clone(),
            computer: computer.clone(),
            account: way.account.called().into(),
        })
    });
    let left = left.collect();
    let job = all.job().map(|j| AddressJob {
        app: j.app,
        computer: j.computer,
        step: match j.step {
            kept::Step::Ready => AddressStep::Ready,
            kept::Step::Tunnel => AddressStep::Tunnel,
            kept::Step::Name => AddressStep::Name,
            kept::Step::Outside => AddressStep::Outside,
            kept::Step::Removing => AddressStep::Removing,
        },
        over: j.over,
        error: j.error,
        taken: j.taken,
        copy: j.copy,
    });
    AddressPage {
        offered: all.client.get().is_some(),
        broken,
        sign_in,
        apps: apps.collect(),
        left,
        job,
        header: HEADER.split('-').map(capital).collect::<Vec<_>>().join("-"),
        in_clear: IN_CLEAR.into(),
    }
}

fn capital(word: &str) -> String {
    let (first, rest) = word.split_at(1);
    first.to_ascii_uppercase() + rest
}

/// The home and its addresses, while it has any way to have some.
fn home() -> Result<(&'static Arc<reach::Real>, Arc<Addresses>), String> {
    let reach = reach::home().ok_or("Daedalus is still starting.")?;
    let all = reach.with(|_, places| Ok(places.addresses.clone()))?;
    Ok((reach, all))
}

/// Off the page's own thread: each of these may ask a computer or Cloudflare.
async fn done(
    f: impl FnOnce(&Arc<reach::Real>, &Arc<Addresses>) -> Result<Option<String>, String>
        + Send
        + 'static,
) -> Reply {
    let did = tokio::task::spawn_blocking(move || {
        let (reach, all) = home()?;
        f(reach, &all)
    });
    output(&match did.await.map_err(|_| OpError::Failed)? {
        Ok(says) => json!({ "ok": true, "says": says }),
        Err(reason) => json!({ "ok": false, "reason": reason }),
    })
}

/// By operation id (operations.rs).
pub(super) const HANDLERS: &[(&str, Handler)] = &[
    ("address.page", page_entry),
    ("address.sign_in", sign_in_entry),
    ("address.paste", paste_entry),
    ("address.sign_out", sign_out_entry),
    ("address.read", read_entry),
    ("address.copy", copy_entry),
    ("address.close", close_entry),
    ("address.remove", remove_entry),
    ("address.key", key_entry),
];

fn page_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        ignored(value);
        let read = tokio::task::spawn_blocking(|| {
            let (reach, all) = home()?;
            Ok::<_, String>(page(&**reach, apps(reach)?, &all))
        });
        let read = read.await.map_err(|_| OpError::Failed)?;
        output(&read.map_err(|why| {
            tracing::warn!(why, "addresses: the page");
            OpError::Unavailable
        })?)
    })
}

fn sign_in_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        ignored(value);
        done(|_, all| {
            let client = all.client.get();
            let client = client.ok_or("This home cannot sign in with Cloudflare yet.")?;
            all.job_was_read();
            all.sign_in(&Client {
                id: &client.client,
                rights: &client.rights,
            })?;
            Ok(None)
        })
        .await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pasted {
    address: String,
}

fn paste_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let Pasted { address } = input(value)?;
        done(move |_, all| {
            all.sign.paste(address);
            Ok(None)
        })
        .await
    })
}

fn sign_out_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        ignored(value);
        done(|_, all| {
            all.sign.end();
            Ok(None)
        })
        .await
    })
}

/// How the last change ended, and that a sign-in may be open, were read.
fn read_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        ignored(value);
        done(|_, all| {
            all.job_was_read();
            all.sign.read();
            Ok(None)
        })
        .await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Copy {
    lives: bool,
}

fn copy_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let Copy { lives } = input(value)?;
        done(move |_, all| all.copy_is(lives).map(|()| None)).await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct One {
    app: String,
}

fn close_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let One { app } = input(value)?;
        done(move |reach, all| all.close(&**reach, &app)).await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct On {
    computer: String,
}

fn remove_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let On { computer } = input(value)?;
        done(move |reach, all| {
            let rest = all.sweep(&computer)?;
            go_on(reach, all, rest);
            Ok(None)
        })
        .await
    })
}

/// The key an app has, for the next phone.
fn key_entry(_: &Context, value: Value) -> Boxed<'_> {
    Box::pin(async move {
        let One { app } = input(value)?;
        let read = tokio::task::spawn_blocking(move || key(&app, |app| Ask::Key { app }));
        output(&match read.await.map_err(|_| OpError::Failed)? {
            Ok(key) => json!({ "ok": true, "key": key }),
            Err(reason) => json!({ "ok": false, "reason": reason }),
        })
    })
}

fn key(app: &str, ask: impl FnOnce(String) -> Ask) -> Result<String, String> {
    let (reach, all) = home()?;
    let (rows, _) = all.all()?;
    let row = rows.get(app).ok_or("It has no address on the internet.")?;
    let said = reach.ask(&row.computer, &ask(app.into()));
    let said = said.map_err(|no| no.says(&all.called(&**reach, &row.computer)))?;
    if let Some(why) = said.no {
        return Err(kept::sentence(&why));
    }
    said.key
        .ok_or_else(|| "It has no key on its computer.".into())
}

/// The part of a change that takes its time. A thread that cannot be made ends
/// the program, which a restart mends; a change that never ends would not be.
fn go_on(
    reach: &Arc<reach::Real>,
    all: &Arc<Addresses>,
    rest: impl FnOnce(&Addresses, &dyn Reach) + Send + 'static,
) {
    let (reach, all) = (reach.clone(), all.clone());
    std::thread::spawn(move || rest(&all, &*reach));
}

/// `app` opens to whoever brings its key, from the door that asked for a proof
/// (access/address.rs).
pub(super) fn show(app: String, label: String, domain: String) -> Result<(), String> {
    let (reach, all) = home()?;
    let its = apps(reach)?.remove(&app);
    let its = its.ok_or("This app cannot have an address on the internet.")?;
    // One that was begun goes on: the app starts again when it hears its name.
    if !its.runs && !all.all()?.0.contains_key(&app) {
        return Err(format!("{} does not run yet.", its.name));
    }
    let rest = all.show(&Show {
        app,
        computer: its.computer,
        label,
        domain,
    })?;
    go_on(reach, &all, rest);
    Ok(())
}

/// Every phone and browser needs the new one from now on.
pub(super) fn new_key(app: &str) -> Result<String, String> {
    key(app, |app| Ask::NewKey { app })
}

#[cfg(test)]
mod tests;
