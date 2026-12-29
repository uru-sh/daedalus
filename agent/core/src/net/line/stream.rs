//! A talk, as the blocking rest of the agent reads and writes it.

use std::future::Future;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

use iroh::endpoint::{RecvStream, SendStream};
use tokio::{sync::watch, time::timeout};

use super::{
    held::{gone, Held},
    runtime,
};
use crate::util::LockExt;

/// One talk over a line, with what the link and the pipes use of a
/// `TcpStream`: blocking reads and writes under the talk's timeouts (a
/// timeout is `WouldBlock`, as a socket's is), half-closes, and clones that
/// share it.
#[derive(Clone)]
pub struct Stream(Arc<Talk>);

struct Talk {
    held: Held,
    tx: Mutex<SendStream>,
    rx: Mutex<RecvStream>,
    read_timeout: Mutex<Option<Duration>>,
    write_timeout: Mutex<Option<Duration>>,
    /// `shutdown(Read)`: reads end, as a socket's do.
    deaf: watch::Sender<bool>,
    finished: AtomicBool,
}

/// `what`, unless `limit` passes first.
async fn within<T>(
    limit: Option<Duration>,
    what: impl Future<Output = io::Result<T>>,
) -> io::Result<T> {
    match limit {
        None => what.await,
        Some(limit) => match timeout(limit, what).await {
            Ok(done) => done,
            Err(_) => Err(io::ErrorKind::WouldBlock.into()),
        },
    }
}

impl Stream {
    pub(super) fn new(held: Held, tx: SendStream, rx: RecvStream) -> Self {
        Self(Arc::new(Talk {
            held,
            tx: Mutex::new(tx),
            rx: Mutex::new(rx),
            read_timeout: Mutex::default(),
            write_timeout: Mutex::default(),
            deaf: watch::Sender::new(false),
            finished: AtomicBool::new(false),
        }))
    }

    pub fn held(&self) -> &Held {
        &self.0.held
    }

    pub fn set_read_timeout(&self, d: Option<Duration>) -> io::Result<()> {
        *self.0.read_timeout.lock_ok() = d;
        Ok(())
    }

    pub fn set_write_timeout(&self, d: Option<Duration>) -> io::Result<()> {
        *self.0.write_timeout.lock_ok() = d;
        Ok(())
    }

    /// `Write`: say goodbye, reads go on. `Read`: reads end, and any reader
    /// waiting returns. `Both`: both.
    pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        if matches!(how, Shutdown::Read | Shutdown::Both) {
            self.0.deaf.send_replace(true);
        }
        if matches!(how, Shutdown::Write | Shutdown::Both)
            && !self.0.finished.swap(true, Ordering::SeqCst)
        {
            self.0.tx.lock_ok().finish().map_err(gone)?;
        }
        Ok(())
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let talk = &*self.0;
        let limit = *talk.read_timeout.lock_ok();
        let mut rx = talk.rx.lock_ok();
        let (mut deaf, mut cut) = (talk.deaf.subscribe(), talk.held.here.cut.subscribe());
        let read = async {
            tokio::select! {
                // In this order: what a computer that may not speak sent is
                // not read, even when it is here already.
                biased;
                _ = cut.wait_for(|cut| *cut) => Err(gone("removed")),
                _ = deaf.wait_for(|deaf| *deaf) => Ok(0),
                read = rx.read(buf) => Ok(read.map_err(gone)?.unwrap_or(0)),
            }
        };
        runtime()
            .map_err(io::Error::other)?
            .block_on(within(limit, read))
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let limit = *self.0.write_timeout.lock_ok();
        let mut tx = self.0.tx.lock_ok();
        let write = async { tx.write(buf).await.map_err(gone) };
        runtime()
            .map_err(io::Error::other)?
            .block_on(async { within(limit, write).await })
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
