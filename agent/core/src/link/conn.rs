//! What a link goes over: TLS on a socket, or the talks of a line.

use std::io;
use std::sync::Arc;
use std::time::Duration;

#[cfg(feature = "line")]
use super::talks::Talks;
use super::tls::{Meter, Recv, Tls};

pub enum Conn {
    /// Over TCP, and as one talk to agents 0.50 and 0.51.
    Tls(Box<Tls>),
    #[cfg(feature = "line")]
    Talks(Box<Talks>),
}

impl From<Tls> for Conn {
    fn from(tls: Tls) -> Self {
        Self::Tls(Box::new(tls))
    }
}
#[cfg(feature = "line")]
impl From<Box<Talks>> for Conn {
    fn from(talks: Box<Talks>) -> Self {
        Self::Talks(talks)
    }
}

/// Each variant's own answer.
macro_rules! on {
    ($self:ident, $conn:ident => $do:expr) => {
        match $self {
            Self::Tls($conn) => $do,
            #[cfg(feature = "line")]
            Self::Talks($conn) => $do,
        }
    };
}

impl Conn {
    /// The key the other side proved.
    pub fn peer_key(&self) -> Option<[u8; 32]> {
        match self {
            Self::Tls(tls) => tls.peer_key(),
            #[cfg(feature = "line")]
            Self::Talks(talks) => Some(talks.held().peer),
        }
    }
    pub fn send(&mut self, line: &str) -> io::Result<()> {
        on!(self, conn => conn.send(line))
    }
    pub fn recv(&mut self) -> io::Result<Recv> {
        on!(self, conn => conn.recv())
    }
    pub fn set_max_line(&mut self, n: usize) {
        on!(self, conn => conn.set_max_line(n));
    }
    pub fn set_meter(&mut self, meter: Arc<dyn Meter>) {
        on!(self, conn => conn.set_meter(meter));
    }
    pub fn close(&mut self) {
        on!(self, conn => conn.close());
    }
    pub fn close_gracefully(&mut self, linger: Duration) {
        on!(self, conn => conn.close_gracefully(linger));
    }
}
