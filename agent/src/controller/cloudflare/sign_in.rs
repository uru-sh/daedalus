//! Sign in with Cloudflare, on this computer: a page of theirs in the browser,
//! the way back on 127.0.0.1, and an access key for one change. Nothing of it
//! is kept, and no secret of ours is in it (authorization code with PKCE).
//!
//! It gives a `Key` and nothing else, so a pasted one (`Key::pasted`) can take
//! its place whole. The browser must be on the computer this runs on.
//!
//! **Only trial T1 can confirm** (it needs a client, which nobody has made):
//! - what `Client` holds: its ID, and what the three rights are called there;
//! - that `http://127.0.0.1:8976/callback` is taken as the way back;
//! - that the key opens tunnels, DNS and the list of domains, how long it
//!   lasts, and that a key that ran out is answered with 401.

use std::net::{Ipv4Addr, TcpListener};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tiny_http::{Header, Response, Server};
use zeroize::Zeroizing;

use super::{http, json_of, Key, No};

/// Their page and the exchange are below it (`/oauth2/auth`, `/oauth2/token`).
const DASH: &str = "https://dash.cloudflare.com";
/// Written in the client at Cloudflare, so it cannot be any free one.
const PORT: u16 = 8976;
/// The longest key taken.
const LONGEST: usize = 8192;

/// Daedalus, as Cloudflare knows it. Neither is a secret.
pub struct Client<'a> {
    pub id: &'a str,
    /// The names of the rights, with a space between.
    pub rights: &'a str,
}

/// One sign-in under way. Dropped, it is over and nothing comes of it.
pub struct SignIn {
    /// The page to open.
    pub page: String,
    door: Server,
    back: String,
    client: String,
    dash: String,
    state: String,
    verifier: Zeroizing<String>,
}

impl SignIn {
    pub fn begin(client: &Client) -> Result<Self, String> {
        Self::at(DASH, PORT, client)
    }

    fn at(dash: &str, port: u16, client: &Client) -> Result<Self, String> {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        let (door, port) = door
            .and_then(|d| d.local_addr().map(|at| (d, at.port())))
            .map_err(|_| "Another sign-in with Cloudflare is open on this computer. Finish or close it first.")?;
        let door = Server::from_listener(door, None).map_err(|e| e.to_string())?;
        let back = format!("http://127.0.0.1:{port}/callback");
        let verifier = Zeroizing::new(random());
        let state = random();
        let page = ureq::get(&format!("{dash}/oauth2/auth"))
            .query("response_type", "code")
            .query("client_id", client.id)
            .query("redirect_uri", &back)
            .query("scope", client.rights)
            .query("state", &state)
            .query("code_challenge", &challenge(&verifier))
            .query("code_challenge_method", "S256");
        Ok(Self {
            page: page.url().into(),
            door,
            back,
            client: client.id.into(),
            dash: dash.into(),
            state,
            verifier,
        })
    }

    /// Waits this long for the person to come back. `None`: not yet.
    pub fn wait(&self, long: Duration) -> Result<Option<Key>, String> {
        let end = Instant::now() + long;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let come = self.door.recv_timeout(left).map_err(|e| e.to_string())?;
            let Some(visit) = come else {
                return Ok(None);
            };
            // Any page in the browser can knock here, so only the one that
            // knows this sign-in's own word ends it.
            let Some(code) = self.answer(visit.url()) else {
                let _ = visit.respond(Response::empty(404));
                continue;
            };
            let key = code.and_then(|code| self.exchange(&code));
            let words = match &key {
                Ok(_) => "Connected. You can close this page and go back to Daedalus.",
                Err(why) => why,
            };
            let plain = Header::from_bytes("Content-Type", "text/plain; charset=utf-8");
            let mut page = Response::from_string(words);
            page.add_header(plain.expect("a header of ours"));
            let _ = visit.respond(page);
            return key.map(Some);
        }
    }

    /// The code Cloudflare sent back, or its no. `None`: not for us.
    fn answer(&self, path: &str) -> Option<Result<Zeroizing<String>, String>> {
        let rest = path.strip_prefix("/callback?")?;
        let url = ureq::get(&format!("{}?{rest}", self.back)).request_url();
        let url = url.ok()?;
        let pairs = url.query_pairs();
        let of = |key: &str| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
        let state = of("state")?.as_bytes();
        if !bool::from(state.ct_eq(self.state.as_bytes())) {
            return None;
        }
        Some(match (of("code"), of("error")) {
            (Some(code), None) => Ok(Zeroizing::new(code.into())),
            (_, Some("access_denied")) => {
                Err("You did not allow it at Cloudflare. Nothing was changed.".into())
            }
            (_, why) => Err(format!(
                "Cloudflare did not let this sign-in through ({}). Nothing was changed.",
                word(why.unwrap_or("no reason given"))
            )),
        })
    }

    fn exchange(&self, code: &str) -> Result<Key, String> {
        let to = format!("{}/oauth2/token", self.dash);
        let sent = http(to.starts_with("https:")).post(&to).send_form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &self.back),
            ("client_id", &self.client),
            ("code_verifier", &self.verifier),
        ]);
        let answer = match sent {
            Ok(r) => json_of(r).map_err(|no| no.to_string())?,
            Err(ureq::Error::Status(400..=499, r)) => {
                let answer = json_of(r).unwrap_or_default();
                let why = word(answer["error"].as_str().unwrap_or("no reason given"));
                return Err(format!(
                    "Cloudflare did not finish the sign-in ({why}). Sign in again."
                ));
            }
            Err(_) => return Err(No::NoAnswer.to_string()),
        };
        // Whatever else is in it, a longer-lived key too, is dropped here.
        let bearer = answer["token_type"].as_str().unwrap_or_default();
        let key = answer["access_token"].as_str().unwrap_or_default();
        let fits = (1..=LONGEST).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic());
        if !bearer.eq_ignore_ascii_case("bearer") || !fits {
            return Err(No::Odd.to_string());
        }
        Ok(Key(Zeroizing::new(key.into())))
    }
}

/// 256 bits, as an address can carry them.
fn random() -> String {
    let mut b = Zeroizing::new([0u8; 32]);
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut *b);
    URL_SAFE_NO_PAD.encode(*b)
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier))
}

/// An error's name from outside, as far as it is one.
fn word(from: &str) -> String {
    let ok = |c: &char| c.is_ascii_alphanumeric() || "_- ".contains(*c);
    from.chars().filter(ok).take(60).collect()
}

#[cfg(test)]
mod tests;
