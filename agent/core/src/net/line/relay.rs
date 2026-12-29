//! Whether a relay is there. The relay itself is asked, by its `/healthz`:
//! the proxy before it takes a call too while the relay behind is dead.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use iroh::{
    tls::{default_provider, CaTlsConfig},
    RelayUrl,
};
use rustls::{pki_types::ServerName, ClientConnection, StreamOwned};
use tokio::time::timeout;

/// How long it may take to answer.
const PATIENCE: Duration = Duration::from_secs(3);

/// Whether one of these answers.
pub(super) async fn answers(relays: &[RelayUrl], tls: &CaTlsConfig) -> bool {
    for url in relays {
        let (url, tls) = (url.clone(), tls.clone());
        let asked = tokio::task::spawn_blocking(move || healthy(&url, &tls));
        if let Ok(Ok(Ok(true))) = timeout(PATIENCE, asked).await {
            return true;
        }
    }
    false
}

fn healthy(url: &RelayUrl, tls: &CaTlsConfig) -> Result<bool> {
    let host = url.host_str().context("no name")?;
    let bare = host.trim_matches(['[', ']']);
    let port = url.port_or_known_default().context("no port")?;
    let mut all = (bare, port).to_socket_addrs()?;
    let tcp = all.find_map(|at| TcpStream::connect_timeout(&at, PATIENCE).ok());
    let mut tcp = tcp.context("no answer")?;
    tcp.set_read_timeout(Some(PATIENCE))?;
    tcp.set_write_timeout(Some(PATIENCE))?;
    if url.scheme() == "http" {
        return asked(&mut tcp, host);
    }
    let config = Arc::new(tls.client_config(default_provider())?);
    let name = ServerName::try_from(bare.to_owned())?;
    let mut tls = StreamOwned::new(ClientConnection::new(config, name)?, tcp);
    asked(&mut tls, host)
}

fn asked(on: &mut (impl Read + Write), host: &str) -> Result<bool> {
    let ask = format!("GET /healthz HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n\r\n");
    on.write_all(ask.as_bytes())?;
    let mut said = [0; b"HTTP/1.1 200".len()];
    on.read_exact(&mut said)?;
    Ok(said.ends_with(b" 200"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server that takes one call and says this.
    fn says(what: &'static str) -> bool {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let serves = std::thread::spawn(move || {
            let (mut call, _) = server.accept().unwrap();
            let mut ask = [0; 1024];
            let n = call.read(&mut ask).unwrap();
            assert!(ask[..n].starts_with(b"GET /healthz "));
            call.write_all(what.as_bytes()).unwrap();
        });
        let there = healthy(&url.parse().unwrap(), &CaTlsConfig::default());
        serves.join().unwrap();
        there.unwrap_or(false)
    }

    #[test]
    fn a_proxy_before_a_dead_relay_is_no_relay() {
        assert!(says("HTTP/1.1 200 OK\r\n\r\nok"));
        assert!(!says("HTTP/1.1 502 Bad Gateway\r\n\r\n"));
        // It takes the call, and nobody is behind it.
        assert!(!says(""));
    }
}
