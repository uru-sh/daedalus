//! Sign in with Cloudflare, on this computer: a page of theirs in the browser,
//! the way back on 127.0.0.1, and an access key for one change. Nothing of it
//! is kept, and no secret of ours is in it (authorization code with PKCE).
//!
//! It gives a `Key` and nothing else, so a pasted one (`Key::pasted`) can take
//! its place whole. A browser on another computer cannot open the way back: its
//! person copies that address here (`SignIn::pasted`).
//!
//! **Only trial T1 can confirm** (it needs a client, which nobody has made):
//! - what `Client` holds: its ID, and what the three rights are called there;
//! - that `http://127.0.0.1:8976/callback` is taken as the way back;
//! - that the key opens tunnels, DNS and the list of domains, and how long it
//!   lasts: their papers do not say;
//! - that a bad key, or one that ran out, gets 401, and a missing right 403;
//! - that a client without a secret may end its key (`Ends`).

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tiny_http::{Header, Response, Server};
use zeroize::Zeroizing;

use super::{http, json_of, Key, No};
use crate::util::{write_atomic, Access};

/// Below it: their page `/oauth2/auth`, the exchange `/oauth2/token`, the end
/// `/oauth2/revoke`.
/// https://developers.cloudflare.com/fundamentals/oauth/integrate-with-cloudflare/
const DASH: &str = "https://dash.cloudflare.com";
/// Written in the client at Cloudflare, so it cannot be any free one.
const PORT: u16 = 8976;
/// The longest key taken.
const LONGEST: usize = 8192;
/// A sign-in that nobody finishes is over after this.
const OPEN: Duration = Duration::from_secs(600);
/// Begins the name of the file that says a sign-in may be open.
const NOTE: &str = "cloudflare-sign-in-";

/// What such a file means, for the person to read.
pub const MAY_BE_OPEN: &str = "A sign-in with Cloudflare may still be open. You can end it in your profile at Cloudflare, among the applications you allowed.";

/// The sign-ins that Cloudflare may have open: a crash or a power cut came
/// before the end, or Cloudflare did not say that it ended them. One file each,
/// without the key. Tell the person, then delete these files.
///
/// To be asked at a start: a sign-in that is in use has its file too.
pub fn left_open(notes: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    for file in std::fs::read_dir(notes)? {
        let file = file?;
        if file.file_name().to_string_lossy().starts_with(NOTE) {
            all.push(file.path());
        }
    }
    Ok(all)
}

/// Daedalus, as Cloudflare knows it. Neither is a secret.
pub struct Client<'a> {
    pub id: &'a str,
    /// The names of the rights, with a space between.
    pub rights: &'a str,
}

/// How a key from a sign-in is ended. Their page gives the address and no more;
/// what is sent is the standard's (RFC 7009).
pub(super) struct Ends {
    dash: String,
    client: String,
    /// A key that makes new ones, if they gave one. It is never used.
    longer: Option<Zeroizing<String>>,
    /// Seconds, as they said.
    lasts: Option<u64>,
    /// Says that it may be open, and goes only when it has ended.
    note: PathBuf,
}

impl Ends {
    /// `None`: ended.
    pub(super) fn end(self, key: &str) -> Option<String> {
        let longer = self.longer.as_ref();
        let longer = longer.is_none_or(|k| self.revoke(k, "refresh_token"));
        if self.revoke(key, "access_token") && longer {
            let _ = std::fs::remove_file(&self.note);
            return None;
        }
        let long = match self.lasts {
            Some(s) if longer => format!("It ends by itself after {} minutes.", s.div_ceil(60)),
            _ => "Cloudflare did not say when it ends by itself.".into(),
        };
        Some(format!("Daedalus forgot this sign-in, but Cloudflare did not end it. {long} You can end it in your profile at Cloudflare, among the applications you allowed."))
    }

    fn revoke(&self, key: &str, kind: &str) -> bool {
        let to = format!("{}/oauth2/revoke", self.dash);
        let sent = http(to.starts_with("https:")).post(&to).send_form(&[
            ("token", key),
            ("token_type_hint", kind),
            ("client_id", &self.client),
        ]);
        sent.is_ok_and(|r| r.status() == 200)
    }
}

/// What came of waiting.
pub enum Come {
    /// Nobody yet. The sign-in is still open.
    NotYet(SignIn),
    In(Key),
}

/// One sign-in under way. Its answer uses it up; dropped, nothing comes of it.
pub struct SignIn {
    /// The page to open.
    pub page: String,
    door: Server,
    back: String,
    client: String,
    dash: String,
    state: String,
    verifier: Zeroizing<String>,
    until: Instant,
    notes: PathBuf,
}

impl SignIn {
    /// `notes`: the folder for what `left_open` reads.
    pub fn begin(client: &Client, notes: &Path) -> Result<Self, String> {
        Self::at(DASH, PORT, client, notes)
    }

    pub(in crate::controller) fn at(
        dash: &str,
        port: u16,
        client: &Client,
        notes: &Path,
    ) -> Result<Self, String> {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, port));
        let (door, port) = door
            .and_then(|d| d.local_addr().map(|at| (d, at.port())))
            .map_err(|_| format!("Port {port} of this computer is in use, by another sign-in with Cloudflare or by another program. Finish or close that first."))?;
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
            until: Instant::now() + OPEN,
            notes: notes.into(),
        })
    }

    /// Waits this long for the person to come back.
    pub fn wait(self, long: Duration) -> Result<Come, String> {
        let end = Instant::now() + long;
        loop {
            let now = Instant::now();
            if now >= self.until {
                return Err("Nobody finished this sign-in with Cloudflare. Start it again.".into());
            }
            // Not one visit more, or whoever keeps knocking keeps this waiting.
            if now >= end {
                return Ok(Come::NotYet(self));
            }
            let left = end.min(self.until) - now;
            let come = self.door.recv_timeout(left).map_err(|e| e.to_string())?;
            let Some(visit) = come else { continue };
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
            return key.map(Come::In);
        }
    }

    /// The address that the browser was sent back to, copied by the person: where
    /// the browser is not on this computer, its page does not open. It opens
    /// nothing by itself: it has to have this sign-in's own word, and the other
    /// half of its code never left this computer.
    pub fn pasted(self, address: &str) -> Result<Come, String> {
        let path = address.trim().strip_prefix(&self.back);
        match path.and_then(|rest| self.answer(&format!("/callback{rest}"))) {
            None => Ok(Come::NotYet(self)),
            Some(code) => self.exchange(&*code?).map(Come::In),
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
        // Before there is a key, or a crash could leave one that nobody knows of.
        let note = self.notes.join(format!("{NOTE}{}", random()));
        write_atomic(&note, b"", Access::Private).map_err(|e| {
            format!("This sign-in could not be written down, so it was not finished: {e}")
        })?;
        let may_be_open = |why: String| format!("{why} {MAY_BE_OPEN}");
        let to = format!("{}/oauth2/token", self.dash);
        let sent = http(to.starts_with("https:")).post(&to).send_form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &self.back),
            ("client_id", &self.client),
            ("code_verifier", &self.verifier),
        ]);
        let answer = match sent {
            Ok(r) => json_of(r).map_err(|no| may_be_open(no.to_string()))?,
            Err(ureq::Error::Status(400..=499, r)) => {
                // They gave no key.
                let _ = std::fs::remove_file(&note);
                let answer = json_of(r).unwrap_or_default();
                let why = word(answer["error"].as_str().unwrap_or("no reason given"));
                return Err(format!(
                    "Cloudflare did not finish the sign-in ({why}). Sign in again."
                ));
            }
            Err(_) => {
                let why = "Cloudflare did not answer. Sign in again.";
                return Err(may_be_open(why.into()));
            }
        };
        let bearer = answer["token_type"].as_str().unwrap_or_default();
        let key = answer["access_token"].as_str().unwrap_or_default();
        if key.is_empty() {
            return Err(may_be_open(No::Odd.to_string()));
        }
        let longer = answer["refresh_token"].as_str();
        let mut in_hand = Key {
            text: Zeroizing::new(key.into()),
            ends: Some(Ends {
                dash: self.dash.clone(),
                client: self.client.clone(),
                longer: longer.map(|k| Zeroizing::new(k.into())),
                lasts: answer["expires_in"].as_u64(),
                note,
            }),
        };
        let fits = key.len() <= LONGEST && key.bytes().all(|b| b.is_ascii_graphic());
        if !bearer.eq_ignore_ascii_case("bearer") || !fits {
            let odd = No::Odd.to_string();
            return Err(match in_hand.end() {
                None => odd,
                Some(open) => format!("{odd} {open}"),
            });
        }
        Ok(in_hand)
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
