//! A computer's link over its line (controller/line.rs), under the limits of one over
//! TCP (accept.rs).

use std::sync::Arc;
use std::time::Instant;

use daedalus_core::net::line::{Asked, No};

use super::accept::{serve_connection, serve_met, From};
use super::Registry;
use crate::controller::rotation::{Keys, Served};
use crate::link::talks::Talks;
use crate::net::Sock;
use crate::util::Shutdown;

/// With agents 0.50 and 0.51, as one talk over its line (controller/line.rs),
/// under the same limits.
pub(crate) fn serve_line(
    asked: Asked,
    registry: &Arc<Registry>,
    keys: &Arc<Keys>,
    stop: &Shutdown,
) {
    let held = asked.held().clone();
    let from = From::Line(held.peer);
    let Some(slot) = registry.preauth_slot(from.bucket()) else {
        return asked.no(No::Busy, "");
    };
    let Ok(talk) = asked.yes() else {
        return;
    };
    let stopped = || stop.is_stopped();
    serve_connection(Sock::Line(talk), from, slot, registry, keys, &stopped);
    if let Some(why) = crate::line::away(&held) {
        registry.line_over(&held.peer, Some(why));
    }
}

/// Each message a talk. What the TLS and its handshake say over TCP, the line has
/// proved.
pub(crate) fn serve_talks(
    talks: Talks,
    registry: &Arc<Registry>,
    keys: &Arc<Keys>,
    stop: &Shutdown,
) {
    let held = talks.held().clone();
    let from = From::Line(held.peer);
    let Some(slot) = registry.preauth_slot(from.bucket()) else {
        return;
    };
    let deadline = Instant::now() + registry.limits.preauth_budget;
    let served = Served {
        fingerprint: keys.forward().fingerprint(),
        statement: None,
    };
    let stopped = || stop.is_stopped();
    let met = (Box::new(talks).into(), held.peer, served);
    serve_met(met, from, slot, deadline, registry, keys, &stopped);
    if let Some(why) = crate::line::away(&held) {
        registry.line_over(&held.peer, Some(why));
    }
}
