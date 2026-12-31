//! The second look, once the wall holds and where it knows addresses (Linux):
//! what the program needs is open in it. A packet goes to each address that
//! Cloudflare's names have today. The system refuses one at once where the wall
//! is closed, and says nothing of a network that swallows it: that the program
//! finds out itself, and then it is the network (node/way_in/heard.rs).

use std::io::{ErrorKind, Result};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Where Cloudflare takes tunnels in.
const TUNNEL: [(&str, u16); 2] = [
    ("region1.v2.argotunnel.com", 7844),
    ("region2.v2.argotunnel.com", 7844),
];
/// What Cloudflare can have it ask first (nix/modules/cloudflared/AGENTS.md, `support_tunnel_bootstrap`).
const ASKED: [(&str, u16); 1] = [("api.cftunnel.com", 443)];
/// With no answer to a name in this time there is no internet, and nothing is
/// known of the wall.
const PATIENCE: Duration = Duration::from_secs(5);

fn send(to: SocketAddr) -> Result<()> {
    let any = if to.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    UdpSocket::bind(any)?.send_to(b"0", to).map(drop)
}

fn tried(names: &'static [(&'static str, u16)]) -> Vec<Result<()>> {
    let (tell, told) = mpsc::channel();
    for name in names {
        let tell = tell.clone();
        std::thread::spawn(move || {
            let all = name.to_socket_addrs().into_iter().flatten();
            let _ = tell.send(all.map(send).collect::<Vec<_>>());
        });
    }
    drop(tell);
    let end = Instant::now() + PATIENCE;
    let next = || told.recv_timeout(end.saturating_duration_since(Instant::now()));
    std::iter::from_fn(|| next().ok()).flatten().collect()
}

/// The system refused it, and not one address is open. One that is, is enough:
/// with IPv6 closed the program goes by IPv4.
fn closed(tried: &[Result<()>]) -> bool {
    let refused = |t: &Result<()>| {
        t.as_ref()
            .is_err_and(|e| e.kind() == ErrorKind::PermissionDenied)
    };
    tried.iter().any(refused) && !tried.iter().any(Result::is_ok)
}

/// An error, and nothing is started. That what it may be asked first is closed
/// is only written down.
pub fn look() -> anyhow::Result<()> {
    let asked = std::thread::spawn(|| closed(&tried(&ASKED)));
    if closed(&tried(&TUNNEL)) {
        eprint!("{}", super::line(super::TUNNEL_CLOSED));
        anyhow::bail!("{}", super::TUNNEL_CLOSED);
    }
    if asked.join().unwrap_or(false) {
        eprint!("{}", super::line(super::ASKED_CLOSED));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_address_that_is_open_is_enough() {
        let refused = || Err(ErrorKind::PermissionDenied.into());
        let no_way = || Err(ErrorKind::NetworkUnreachable.into());
        assert!(closed(&[refused(), refused()]));
        // A home with no IPv6, and Cloudflare's IPv4 elsewhere.
        assert!(closed(&[refused(), no_way()]));
        // IPv6 alone is closed.
        assert!(!closed(&[refused(), Ok(())]));
        assert!(!closed(&[Ok(()), refused()]));
        // No internet, or no names: nothing is known of the wall.
        assert!(!closed(&[no_way(), no_way()]));
        assert!(!closed(&[]));
    }
}
