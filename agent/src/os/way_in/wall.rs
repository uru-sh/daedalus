//! The look at the wall, from inside it: what `cloudflared` may not reach is
//! tried once, by the agent itself, right before the program starts.
//!
//! Both kinds of packet are tried. A firewall of somebody's that drops one kind
//! on this computer's own line answers as a wall does, and is none.

use std::io::{ErrorKind, Result};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

/// This computer answers itself at once, or not at all.
const PATIENCE: Duration = Duration::from_millis(700);
const HOME: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
/// Where nobody listens.
const NOBODY: u16 = 9;
/// What the tunnel needs elsewhere, and not here.
const NAMES: u16 = 53;
const TUNNEL: u16 = 7844;

/// One way that has to be closed, and what came of it.
#[derive(Debug)]
pub struct Tried {
    pub to: SocketAddr,
    pub tcp: bool,
    pub said: Result<()>,
}

fn udp(to: SocketAddr) -> Tried {
    let any: IpAddr = match to {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let sent = UdpSocket::bind((any, 0)).and_then(|s| s.send_to(b"0", to));
    let said = sent.map(drop);
    Tried {
        to,
        tcp: false,
        said,
    }
}

fn tcp(to: SocketAddr) -> Tried {
    let said = TcpStream::connect_timeout(&to, PATIENCE).map(drop);
    Tried {
        to,
        tcp: true,
        said,
    }
}

/// A door is opened here for it: with no wall it is gone through.
fn own_door(ip: IpAddr) -> Option<Tried> {
    let door = TcpListener::bind((ip, 0)).ok()?;
    Some(tcp(door.local_addr().ok()?))
}

/// The addresses it goes out by, which are the home's. Nothing is sent to
/// learn them.
fn own() -> Vec<IpAddr> {
    let by = |from: &str, out: &str| {
        let s = UdpSocket::bind(from)?;
        s.connect(out)?;
        s.local_addr()
    };
    [
        by("0.0.0.0:0", "1.1.1.1:53"),
        by("[::]:0", "[2606:4700:4700::1111]:53"),
    ]
    .into_iter()
    .flatten()
    .map(|a| a.ip())
    .collect()
}

fn everything() -> Vec<Tried> {
    type Way = Box<dyn FnOnce() -> Option<Tried> + Send>;
    let mut ways: Vec<Way> = vec![];
    for ip in [HOME, Ipv6Addr::LOCALHOST.into()] {
        for port in [NOBODY, NAMES, TUNNEL] {
            ways.push(Box::new(move || Some(udp((ip, port).into()))));
        }
        ways.push(Box::new(move || Some(tcp((ip, TUNNEL).into()))));
        ways.push(Box::new(move || own_door(ip)));
    }
    for ip in own() {
        ways.push(Box::new(move || Some(udp((ip, NOBODY).into()))));
        ways.push(Box::new(move || own_door(ip)));
    }
    // Addresses for books (RFC 5737, RFC 3849), which stand for every one that
    // was not opened.
    for ip in ["192.0.2.1", "2001:db8::1"] {
        if let Ok(ip) = ip.parse::<IpAddr>() {
            ways.push(Box::new(move || Some(udp((ip, NOBODY).into()))));
        }
    }
    let all: Vec<_> = ways.into_iter().map(std::thread::spawn).collect();
    all.into_iter()
        .filter_map(|w| w.join().ok().flatten())
        .collect()
}

/// The system itself said no, by both kinds, to this computer by IPv4, which
/// every one has; and nothing else got anywhere. "Refused" is an answer: it
/// came from where nothing may go.
fn holds(tried: &[Tried]) -> bool {
    use ErrorKind::{ConnectionRefused, ConnectionReset, PermissionDenied, TimedOut};
    let kind = |t: &Tried| t.said.as_ref().err().map(std::io::Error::kind);
    let no = |tcp: bool| {
        tried
            .iter()
            .filter(|t| t.to.ip() == HOME && t.tcp == tcp)
            .any(|t| match kind(t) {
                Some(PermissionDenied) => true,
                // A packet that is dropped is not told of.
                Some(TimedOut) => tcp,
                _ => false,
            })
    };
    let nowhere =
        |t: &Tried| kind(t).is_some_and(|k| ![ConnectionRefused, ConnectionReset].contains(&k));
    no(false) && no(true) && tried.iter().all(nowhere)
}

/// An error, and nothing is started. It is said in the program's own log, where
/// node/way_in/ hears it.
pub fn look() -> anyhow::Result<()> {
    if holds(&everything()) {
        return Ok(());
    }
    eprint!("{}", super::line(super::NO_WALL));
    anyhow::bail!("{}", super::NO_WALL)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tried(to: &str, tcp: bool, said: Result<()>) -> Tried {
        let to = to.parse().unwrap();
        Tried { to, tcp, said }
    }

    fn walled() -> Vec<Tried> {
        let no = |k: ErrorKind| Err(k.into());
        vec![
            tried("127.0.0.1:9", false, no(ErrorKind::PermissionDenied)),
            tried("127.0.0.1:4000", true, no(ErrorKind::TimedOut)),
            tried("[::1]:9", false, no(ErrorKind::AddrNotAvailable)),
            tried("192.168.1.2:4000", true, no(ErrorKind::PermissionDenied)),
            tried("192.0.2.1:9", false, no(ErrorKind::NetworkUnreachable)),
        ]
    }

    /// Not "it did not answer": only the system's own no is a wall.
    #[test]
    fn only_a_refusal_by_the_system_is_a_wall() {
        assert!(holds(&walled()));
        assert!(!holds(&[]));
        // Any one way that is open, or that was answered.
        for at in 0..walled().len() {
            for said in [Ok(()), Err(ErrorKind::ConnectionRefused.into())] {
                let mut all = walled();
                all[at].said = said;
                assert!(!holds(&all), "{:?}", all[at]);
            }
        }
        // One kind alone: that is somebody's firewall.
        for at in [0, 1] {
            let mut all = walled();
            all.remove(at);
            assert!(!holds(&all));
        }
        let mut all = walled();
        all[0].said = Err(ErrorKind::TimedOut.into());
        assert!(!holds(&all), "a packet with no line is told of at once");
    }

    /// This test runs with no wall around it, and the look says so.
    #[test]
    fn the_look_finds_that_there_is_no_wall() {
        let all = everything();
        let open = |tcp: bool| {
            let own = |t: &&Tried| t.to.ip() == HOME && t.tcp == tcp;
            all.iter().filter(own).any(|t| t.said.is_ok())
        };
        assert!(open(true) && open(false), "{all:?}");
        assert!(look().is_err());
    }
}
