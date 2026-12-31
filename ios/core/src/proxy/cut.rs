//! What the app hears of a connection's end: a goodbye when the box said one,
//! and otherwise a reset, once `Conn::shut` has cut it.

use std::io::{self, Write};
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

use daedalus_core::util::LockExt;

use super::Shared;

/// How long a write to an app that does not read waits before it looks
/// whether the connection was cut.
pub(super) const CUT_LOOK: Duration = Duration::from_millis(250);

/// The app's socket, for what the box sends. An app that reads slowly is
/// waited for, until the connection is cut.
pub(super) struct ToApp<'a> {
    pub(super) client: TcpStream,
    pub(super) shared: &'a Shared,
    pub(super) id: u64,
}

impl ToApp<'_> {
    fn cut(&self) -> bool {
        let conns = self.shared.conns.lock_ok();
        conns.open.get(&self.id).is_none_or(|c| c.cut)
    }

    /// The box said goodbye: so does this, unless what ended the reading was
    /// the cut.
    pub(super) fn goodbye(&self) {
        let mut conns = self.shared.conns.lock_ok();
        if let Some(c) = conns.open.get_mut(&self.id).filter(|c| !c.cut) {
            c.whole = true;
            let _ = self.client.shutdown(Shutdown::Write);
        }
    }
}

impl Write for ToApp<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        loop {
            match self.client.write(buf) {
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) && !self.cut() => {}
                wrote => return wrote,
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use super::super::tests::{connected, until};
    use super::super::{Dial, Proxy, Remote};
    use super::*;

    /// A box that sends `left` bytes, and then is cut off.
    #[derive(Clone)]
    struct Cut {
        left: usize,
        sent: Arc<AtomicUsize>,
    }

    impl Read for Cut {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.left);
            self.left -= n;
            self.sent.fetch_add(n, Ordering::SeqCst);
            match n {
                0 => Err(io::ErrorKind::ConnectionReset.into()),
                n => Ok(n),
            }
        }
    }

    impl Write for Cut {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Remote for Cut {
        fn another(&self) -> io::Result<Box<dyn Remote>> {
            Ok(Box::new(self.clone()))
        }

        fn shutdown(&self, _: Shutdown) {}
    }

    impl Dial for Cut {
        fn dial(&self, _: u16, _: Duration) -> Result<Box<dyn Remote>, String> {
            Ok(Box::new(self.clone()))
        }
    }

    #[test]
    fn what_was_cut_never_ends_as_if_it_were_whole() {
        let sent = Arc::new(AtomicUsize::new(0));
        let box_of = |left, sent: &Arc<AtomicUsize>| {
            let sent = Arc::clone(sent);
            Arc::new(Cut { left, sent })
        };
        // The box's side breaks.
        let p = Proxy::start(box_of(100_000, &sent), 443).unwrap();
        let mut got = Vec::new();
        let ended = connected(&p, "box:443").read_to_end(&mut got);
        assert!(ended.is_err(), "{ended:?} after {} bytes", got.len());
        // Stopped while the app does not read: at once, and it is told.
        let p = Proxy::start(box_of(usize::MAX, &sent), 443).unwrap();
        let mut s = connected(&p, "box:443");
        let before = AtomicUsize::new(0);
        until("the app's side is full", || {
            let now = sent.load(Ordering::SeqCst);
            now > 0 && before.swap(now, Ordering::SeqCst) == now
        });
        p.stop();
        let ended = s.read_to_end(&mut got);
        assert!(ended.is_err(), "{ended:?} after {} bytes", got.len());
    }
}
