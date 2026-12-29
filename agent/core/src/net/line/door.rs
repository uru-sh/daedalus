//! Who comes in: the callers that prove themselves, few at once, and the
//! proof both sides give.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use iroh::endpoint::{Connection, Incoming, IncomingAddr, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::{held::Held, watch::BEAT, Lines, Speaks, Who};
use crate::identity::Identity;
use crate::meeting::{
    join,
    signed::{self, Bytes32},
};
use crate::util::LockExt;

/// What the proofs are for.
pub(super) const DIALS: &[u8] = b"dials";
pub(super) const ANSWERS: &[u8] = b"answers";
/// The longest proof, in bytes.
const MAX: usize = 1024;
/// How long a caller has to prove its key, and a talk to say its name.
pub(super) const PROVE: Duration = Duration::from_secs(10);
/// The callers that are proving themselves at once: in all, and from one
/// address.
const PROVING: usize = 32;
const PROVING_EACH: usize = 4;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    key: Bytes32,
}

/// The callers that are proving themselves.
pub(super) struct Door {
    all: Arc<Semaphore>,
    each: Arc<Mutex<HashMap<String, usize>>>,
}
impl Default for Door {
    fn default() -> Self {
        Self {
            all: Arc::new(Semaphore::new(PROVING)),
            each: Arc::default(),
        }
    }
}
pub(super) struct Place {
    from: String,
    each: Arc<Mutex<HashMap<String, usize>>>,
    _one: OwnedSemaphorePermit,
}
impl Drop for Place {
    fn drop(&mut self) {
        let mut each = self.each.lock_ok();
        if let Some(n) = each.get_mut(&self.from) {
            *n -= 1;
            if *n == 0 {
                each.remove(&self.from);
            }
        }
    }
}
impl Door {
    pub(super) fn place(&self, calling: &Incoming) -> Option<Place> {
        let from = match calling.remote_addr() {
            IncomingAddr::Ip(at) => at.ip().to_string(),
            IncomingAddr::Relay { endpoint_id, .. } => endpoint_id.to_string(),
            _ => return None,
        };
        let one = self.all.clone().try_acquire_owned().ok()?;
        let mut each = self.each.lock_ok();
        let n = each.entry(from.clone()).or_default();
        if *n >= PROVING_EACH {
            return None;
        }
        *n += 1;
        drop(each);
        Some(Place {
            from,
            each: self.each.clone(),
            _one: one,
        })
    }
}

/// A caller, once it proved its key and `speaks` knows it.
pub(super) async fn met(
    id: &Identity,
    calling: Incoming,
    speaks: &Speaks,
    lines: &Arc<Lines>,
) -> Result<Held> {
    let connection = calling.await?;
    let (mut tx, mut rx) = connection.accept_bi().await?;
    let key = peer(&connection, DIALS, &mut rx).await?;
    let Some(who) = asked(speaks, key).await else {
        connection.close(1u32.into(), b"");
        anyhow::bail!("a computer that may not speak here");
    };
    prove(id, &connection, ANSWERS, &mut tx).await?;
    // A phone says itself that it is there.
    let beat = Some(BEAT).filter(|_| who == Who::Computer);
    Ok(Held::new(connection, (key, who), beat, lines))
}

/// The question, off the runtime's own threads. No answer is a no.
pub(super) async fn asked(speaks: &Speaks, key: [u8; 32]) -> Option<Who> {
    let speaks = speaks.clone();
    let asked = tokio::task::spawn_blocking(move || speaks(&key)).await;
    asked.ok().flatten()
}

pub(super) async fn prove(
    id: &Identity,
    on: &Connection,
    part: &[u8],
    tx: &mut SendStream,
) -> Result<()> {
    let key = Bytes32(id.public_key().to_bytes());
    let text = signed::sign(id, on.alpn(), &bound(on, part)?, &Proof { key })?;
    tx.write_all(&u16::try_from(text.len())?.to_be_bytes())
        .await?;
    tx.write_all(text.as_bytes()).await?;
    Ok(())
}

/// A value of this connection alone, and the part its signer has in it. The
/// protocol both agreed on is the label, and what the proof is signed for.
fn bound(on: &Connection, part: &[u8]) -> Result<Vec<u8>> {
    let mut value = [0; 32];
    on.export_keying_material(&mut value, on.alpn(), b"")
        .ok()
        .context("no value of this connection")?;
    let mut out = vec![];
    join(&mut out, &[part, &value]);
    Ok(out)
}

pub(super) async fn peer(on: &Connection, part: &[u8], rx: &mut RecvStream) -> Result<[u8; 32]> {
    let mut length = [0; 2];
    rx.read_exact(&mut length).await?;
    let length = usize::from(u16::from_be_bytes(length));
    ensure!(length <= MAX, "not a proof");
    let mut text = vec![0; length];
    rx.read_exact(&mut text).await?;
    let text = std::str::from_utf8(&text)?;
    let bound = bound(on, part)?;
    let proof: Proof = signed::open(text, MAX, on.alpn(), &bound, |p: &Proof| p.key.0)?;
    Ok(proof.key.0)
}
