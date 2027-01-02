//! The first page of a home without a domain (card 10.5), for its owner: what
//! `controller/home/apps.rs` knows on a computer that keeps its home by itself,
//! and `server.rs` on one that NixOS makes. A server with a domain has no such
//! page, and answers "missing".
pub(in crate::service) mod server;

use super::operations::{ignored, input, output, Context, OpError, Reply};
use crate::controller::home::{apps, models};
use crate::controller::placed::disks::Picked;
use crate::controller::questions::Answers;
use crate::core::shared::Shared;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

static HOME: OnceLock<Arc<Shared>> = OnceLock::new();

pub(in crate::service) fn provide(shared: &Arc<Shared>) {
    let _ = HOME.set(Arc::clone(shared));
}

/// The computer that keeps this home by itself, if it does.
pub(super) fn shared() -> Option<&'static Arc<Shared>> {
    HOME.get()
}

/// Whether a computer keeps this home by itself: this page is all of it.
pub(super) fn here() -> bool {
    HOME.get().is_some()
}

/// The computer that keeps this home, where it runs the apps itself.
pub(super) fn first() -> Option<Arc<Shared>> {
    HOME.get().cloned()
}

/// Of a server that has this page, whether it is the one to begin with:
/// nothing runs yet.
pub(super) async fn begins(ctx: &Context) -> Option<bool> {
    match server::here() {
        true => Some(server::begins(ctx).await),
        false => None,
    }
}

#[derive(Deserialize)]
struct Pick {
    id: String,
    /// Yes or no, by the setting. One that is not said stays as it was.
    #[serde(default)]
    answers: Answers,
    /// The disk for each folder people bring things to; null: this computer's
    /// own. One that is not said stays as it was.
    #[serde(default)]
    disks: Picked,
}
#[derive(Deserialize)]
struct Switch {
    on: bool,
}

/// Whether this computer runs models for its home: its own switch, as in its
/// window.
async fn set_models(ctx: &Context, on: bool) -> Reply {
    if !here() {
        return Err(OpError::Missing);
    }
    let ran = tokio::task::spawn_blocking(move || models::allow(on));
    ran.await.map_err(|_| OpError::Failed)?;
    answer(ctx, None).await
}

/// The home as it stands, after `pick` when there is one. It reads the disk and
/// the computer, so not on the web's own thread.
async fn answer(ctx: &Context, pick: Option<Pick>) -> Reply {
    if server::here() {
        if let Some(pick) = pick {
            server::add(ctx, &pick.id, &pick.answers).await?;
        }
        return said(&server::own(ctx).await?);
    }
    let shared = shared().ok_or(OpError::Missing)?;
    // An app is on one computer: one that another has cannot be picked here.
    let mut elsewhere: BTreeMap<String, String> = BTreeMap::new();
    for id in apps::ids() {
        if let Some(why) = super::placing::elsewhere(id).await {
            elsewhere.insert(id.into(), why);
        }
    }
    let mut pick = pick.filter(|p| !elsewhere.contains_key(p.id.as_str()));
    if let Some(Pick { id, .. }) = &pick {
        let known = apps::ids().into_iter().find(|i| i == id);
        let known = known.ok_or(OpError::Failed)?;
        if let Some(why) = super::placing::comes_home(known).await? {
            elsewhere.insert(known.into(), why);
            pick = None;
        }
    }
    let by = pick.is_some().then(super::site::actor).transpose()?;
    let home = super::placing::work(move |_, record| {
        let picked = pick.zip(by);
        let no = picked.and_then(|(p, by)| {
            let report = shared.containers.get();
            let said = (&p.answers, p.disks);
            let why = apps::add(record, &p.id, said, report.as_ref(), &by).err()?;
            Some((why, p.id))
        });
        if let Some((why, id)) = no {
            elsewhere.entry(id).or_insert(why);
        }
        let mut home = apps::own(shared, record).map_err(|why| {
            tracing::warn!(error = why, "home's page");
            OpError::Failed
        })?;
        for app in &mut home.apps {
            if let Some(why) = elsewhere.remove(app.id.as_str()) {
                app.problem = Some(why);
            }
        }
        Ok(home)
    });
    said(&home.await?)
}

/// Also in the words the pages of before look for.
fn said(home: &apps::OwnHome) -> Reply {
    let mut home = serde_json::json!(home);
    super::before::own_home(&mut home);
    output(&home)
}

type Answer<'a> = Pin<Box<dyn Future<Output = Reply> + Send + 'a>>;

pub(super) fn own_entry(ctx: &Context, value: Value) -> Answer<'_> {
    ignored(value);
    Box::pin(answer(ctx, None))
}
pub(super) fn set_models_entry(ctx: &Context, value: Value) -> Answer<'_> {
    Box::pin(async move { set_models(ctx, input::<Switch>(value)?.on).await })
}
pub(super) fn add_app_entry(ctx: &Context, value: Value) -> Answer<'_> {
    Box::pin(async move { answer(ctx, Some(input(value)?)).await })
}
