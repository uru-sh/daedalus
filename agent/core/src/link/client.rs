//! A node's side of the link, as far as every node shares it: opening a
//! connection (`open`: the dial, both keys proved, `hello` and its answer),
//! how an attempt ends (`Ended`), a rotation's check (`take_rotate`). The
//! conversation after it is the agent's own (agent/src/node/link.rs), or a
//! light node's (light.rs).

use std::time::Instant;

use serde_json::Value;

use super::conn::Conn;
use super::tls::{self, Recv};
use super::wire::{self, name, Hello, Incoming, NodeState, RotateParams, Welcome};
use super::HANDSHAKE_TIMEOUT;
use crate::ipc::rpc::{ApiError, ErrorCode};
use crate::net::Dialer;

/// How one attempt ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// Asked to stop.
    Stopped,
    /// The connection was up and approved or pending, then ended.
    Dropped(String),
    /// The controller could not be reached or refused this machine.
    Failed(String),
    /// The controller presented another key than the trusted one.
    /// `presented_unproven` is what its certificate carried, before any
    /// signature proved the peer holds it: shown, never trusted.
    KeyChanged {
        presented_unproven: [u8; 32],
        pinned: [u8; 32],
    },
    /// The box turned this machine away.
    Revoked,
    /// The controller speaks another protocol.
    Version(String),
    /// The controller handed its trust to a new key, and this machine
    /// re-pinned from `from` to `new` (the keys's digests): connect again
    /// under it.
    Rotated { from: [u8; 32], new: [u8; 32] },
}

/// A connection the controller answered `hello` on.
pub struct Opened {
    pub conn: Conn,
    pub welcome: Welcome,
    /// The key the handshake proved: the pinned one.
    pub controller_key: [u8; 32],
}

impl Opened {
    /// The six digits to compare with the box's page while this device
    /// waits: made here from the box key this connection proved and this
    /// device's own `key`, never taken from the wire. None from a box that
    /// sent no nonce, or for a device that does not wait.
    pub fn pairing_code(&self, key: &[u8; 32]) -> Option<String> {
        if self.welcome.state != NodeState::Pending {
            return None;
        }
        let mut nonce = [0; 32];
        hex::decode_to_slice(self.welcome.pairing.as_deref()?, &mut nonce).ok()?;
        Some(crate::pairing_code::pairing_code(
            &self.controller_key,
            key,
            &nonce,
        ))
    }
}

/// Connect to `address` through `dialer`, accept the controller only by
/// `pin` (the SHA-256 of its key), say `hello` and read its answer — each
/// step within `HANDSHAKE_TIMEOUT`.
pub fn open(
    dialer: &Dialer,
    client: &tls::Client,
    address: &str,
    pin: [u8; 32],
    hello: &Hello,
) -> Result<Opened, Ended> {
    let sock = dialer
        .connect(address, HANDSHAKE_TIMEOUT)
        .map_err(Ended::Failed)?;
    let conn = client.connect(sock, pin, HANDSHAKE_TIMEOUT);
    open_on(conn.map(Conn::from), hello)
}

/// A connection to the front of the home (controller/visits.rs): what is
/// written is a request to an app, what is read its answer. The home lets in
/// the phones that are its own.
pub fn visit(
    dialer: &Dialer,
    client: &tls::Client,
    address: &str,
    pin: [u8; 32],
) -> Result<super::stream::Stream, String> {
    let sock = dialer.connect(address, HANDSHAKE_TIMEOUT)?;
    let mut tls = match client.connect(sock, pin, HANDSHAKE_TIMEOUT) {
        Ok(tls) => tls,
        Err(tls::ConnectError::Io(e)) => return Err(format!("TLS: {e}")),
        Err(tls::ConnectError::KeyMismatch { .. }) => return Err("another home answered".into()),
    };
    tls.send(&wire::request(1, name::VISIT, &()))
        .map_err(|e| format!("visit: {e}"))?;
    let until = Instant::now() + HANDSHAKE_TIMEOUT;
    while Instant::now() < until {
        match tls.recv() {
            Ok(Recv::Line(l)) => match Incoming::parse(&l) {
                Ok(Incoming::Answer { result: Ok(_), .. }) => {
                    return super::stream::Stream::new(tls).map_err(|e| e.to_string())
                }
                Ok(Incoming::Answer { result: Err(e), .. }) => return Err(e.msg),
                _ => {}
            },
            Ok(Recv::Idle) => {}
            Ok(Recv::Closed) => break,
            Err(e) => return Err(format!("visit: {e}")),
        }
    }
    Err("your home did not answer".into())
}

/// The same over a connection that is there already, once the other side proved
/// its key on it or failed to.
pub fn open_on(conn: Result<Conn, tls::ConnectError>, hello: &Hello) -> Result<Opened, Ended> {
    let mut conn = match conn {
        Ok(conn) => conn,
        Err(tls::ConnectError::KeyMismatch {
            presented_unproven,
            pinned,
        }) => {
            return Err(Ended::KeyChanged {
                presented_unproven,
                pinned,
            })
        }
        Err(tls::ConnectError::Io(e)) => return Err(Ended::Failed(format!("TLS: {e}"))),
    };
    let Some(controller_key) = conn.peer_key() else {
        return Err(Ended::Failed("the controller presented no key".into()));
    };
    if let Err(e) = conn.send(&wire::request(1, name::HELLO, hello)) {
        return Err(Ended::Failed(format!("hello: {e}")));
    }
    let until = Instant::now() + HANDSHAKE_TIMEOUT;
    let welcome: Welcome = loop {
        match conn.recv() {
            Ok(Recv::Line(l)) => match Incoming::parse(&l) {
                Ok(Incoming::Answer {
                    id: Some(1),
                    result: Ok(v),
                }) => match serde_json::from_value(v) {
                    Ok(w) => break w,
                    Err(e) => return Err(Ended::Failed(format!("the controller's answer: {e}"))),
                },
                Ok(Incoming::Answer { result: Err(e), .. }) => {
                    conn.close();
                    return Err(match e.code {
                        ErrorCode::Version => Ended::Version(e.msg),
                        ErrorCode::Revoked => Ended::Revoked,
                        _ => Ended::Failed(format!("refused: {}", e.msg)),
                    });
                }
                _ => continue,
            },
            Ok(Recv::Idle) if Instant::now() < until => continue,
            Ok(Recv::Idle) => return Err(Ended::Failed("no answer to hello".into())),
            Ok(Recv::Closed) => return Err(Ended::Failed("closed before answering hello".into())),
            Err(e) => return Err(Ended::Failed(format!("hello: {e}"))),
        }
    };
    Ok(Opened {
        conn,
        welcome,
        controller_key,
    })
}

/// Check a rotation statement against `pinned`, the key this connection's
/// handshake proved: the new key, when `pinned` signed it.
pub fn take_rotate(pinned: &[u8; 32], p: Value) -> Result<[u8; 32], ApiError> {
    let params: RotateParams = serde_json::from_value(p)
        .map_err(|e| ApiError::new(ErrorCode::BadRequest, format!("rotate: {e}")))?;
    let new = crate::identity::parse_public_key(&params.new_public_key)
        .map_err(|e| ApiError::new(ErrorCode::BadRequest, format!("rotate: {e}")))?;
    let sig = hex::decode(&params.signature)
        .map_err(|_| ApiError::new(ErrorCode::BadRequest, "rotate: the signature is not hex"))?;
    if !crate::identity::verify_rotation(pinned, &new, &sig) {
        return Err(ApiError::new(
            ErrorCode::Forbidden,
            "rotate: the statement is not the trusted controller key's; nothing re-pinned",
        ));
    }
    Ok(new)
}
