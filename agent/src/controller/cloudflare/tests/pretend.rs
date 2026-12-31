//! A pretend Cloudflare on 127.0.0.1, after its API papers of December 2026
//! (developers.cloudflare.com/api: zones, dns/records, tunnels). What the
//! papers do not say, and is a guess here: the number of each refusal, and
//! that a second tunnel of one name is refused.

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use serde_json::{json, Value};
use tiny_http::{Header, Request, Response, Server};

use crate::controller::cloudflare::{Cloudflare, Key};
use crate::util::LockExt;

pub const ACCOUNT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
/// Of nobody: no scanner of secrets has to stop here.
pub const KEY: &str = "pretend-key-pretend-key-pretend-key-00";

type Does = fn(&mut State);

#[derive(Default)]
pub struct State {
    pub zones: Vec<Value>,
    /// Each with its `zone`, which no answer shows.
    pub records: Vec<Value>,
    pub tunnels: Vec<Value>,
    pub asked: usize,
    pub writes: Vec<String>,
    /// The request of this number is the last that is heard: is it still done?
    pub cut: Option<(usize, bool)>,
    /// Every request is answered with this.
    pub only: Option<(u16, Value)>,
    /// Domains that the key was not given.
    pub hidden: Vec<String>,
    /// No record of this name is taken.
    pub refuses: Option<String>,
    /// Says yes to a deletion and does nothing.
    pub deaf: bool,
    /// Gives the zones of every account, whichever is asked for.
    pub all_accounts: bool,
    /// Every list of records ends with the same "next".
    pub repeats: bool,
    /// Somebody else, just before the request of this number is done.
    pub meanwhile: Option<(usize, Does)>,
    made: u32,
}

pub struct Pretend {
    pub state: Arc<Mutex<State>>,
    base: String,
    server: Arc<Server>,
    thread: Option<JoinHandle<()>>,
}

pub fn zone(letter: char) -> String {
    letter.to_string().repeat(32)
}

impl Pretend {
    pub fn new() -> Self {
        let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
        let base = format!("http://{}", server.server_addr());
        let state = Arc::new(Mutex::new(State::default()));
        let (s, here) = (state.clone(), server.clone());
        let thread = Some(std::thread::spawn(move || {
            for request in here.incoming_requests() {
                answer(&s, request);
            }
        }));
        let new = Self {
            state,
            base,
            server,
            thread,
        };
        new.domain('b', "example.com", "active");
        new
    }

    /// With the right key.
    pub fn cloudflare(&self) -> Cloudflare {
        self.with(KEY)
    }
    pub fn with(&self, key: &str) -> Cloudflare {
        self.by(Key::pasted(key).unwrap())
    }
    pub fn by(&self, key: Key) -> Cloudflare {
        Cloudflare::at(self.base.clone(), key)
    }

    pub fn domain(&self, letter: char, name: &str, status: &str) {
        let zone = json!({"id": zone(letter), "name": name, "status": status,
            "account": {"id": ACCOUNT, "name": "Somebody"}});
        self.state.lock_ok().zones.push(zone);
    }

    /// A record that is there already; answers with it, to look for it later.
    pub fn record(&self, letter: char, kind: &str, name: &str, to: &str, comment: &str) -> Value {
        let mut s = self.state.lock_ok();
        s.made += 1;
        let mut r = json!({"zone": zone(letter), "id": format!("{:032x}", s.made),
            "type": kind, "name": name, "content": to, "proxied": kind == "CNAME", "ttl": 1});
        // Left out where there is none, as the real one does.
        if !comment.is_empty() {
            r["comment"] = comment.into();
        }
        s.records.push(r.clone());
        r
    }

    pub fn tunnel(&self, name: &str, status: &str) -> String {
        let mut s = self.state.lock_ok();
        s.make_tunnel(name, status)
    }

    pub fn records(&self) -> Vec<Value> {
        self.state.lock_ok().records.clone()
    }
    pub fn has(&self, record: &Value) -> bool {
        self.records().contains(record)
    }
    /// The names that lead to a tunnel, and the tunnels that are there.
    pub fn stands(&self) -> (Vec<String>, Vec<String>) {
        let s = self.state.lock_ok();
        let text = |v: &Value| v.as_str().unwrap().to_string();
        let led = |r: &&Value| text(&r["content"]).ends_with(".cfargotunnel.com");
        let mut names: Vec<_> = s
            .records
            .iter()
            .filter(led)
            .map(|r| text(&r["name"]))
            .collect();
        names.sort();
        let live = s.tunnels.iter().filter(|t| t["deleted_at"].is_null());
        (names, live.map(|t| text(&t["name"])).collect())
    }
}

impl Drop for Pretend {
    fn drop(&mut self) {
        self.server.unblock();
        let _ = self.thread.take().unwrap().join();
    }
}

impl State {
    fn make_tunnel(&mut self, name: &str, status: &str) -> String {
        self.made += 1;
        let id = format!("00000000-0000-4000-8000-{:012x}", self.made);
        let tunnel = json!({"id": id, "name": name, "status": status, "deleted_at": null,
            "account_tag": ACCOUNT, "tun_type": "cfd_tunnel", "config_src": "local"});
        self.tunnels.push(tunnel);
        id
    }

    fn does(
        &mut self,
        method: &str,
        path: &[&str],
        q: &dyn Fn(&str) -> Option<String>,
        body: Value,
    ) -> (u16, Value) {
        let number = |key, or: usize| q(key).map_or(or, |n| n.parse().unwrap());
        let good = |result: Value| json!({"success": true, "errors": [], "messages": [], "result": result});
        let page = |all: Vec<Value>, most: usize| {
            let (page, per) = (number("page", 1), number("per_page", 20));
            if per > most {
                return no(400, 1004, "per_page is too large");
            }
            let some: Vec<_> = all
                .iter()
                .skip((page - 1) * per)
                .take(per)
                .cloned()
                .collect();
            let mut said = good(json!(some));
            said["result_info"] = json!({"count": some.len(), "page": page, "per_page": per,
                "total_count": all.len()});
            (200, said)
        };
        match (method, path) {
            ("GET", ["zones"]) => {
                let of = q("account.id");
                let shown = |z: &&Value| {
                    !self.hidden.iter().any(|h| z["name"] == **h)
                        && (self.all_accounts
                            || of.as_ref().is_none_or(|a| z["account"]["id"] == **a))
                };
                page(self.zones.iter().filter(shown).cloned().collect(), 50)
            }
            ("GET", ["zones", zone, "dns_records"]) => {
                let all = self.records.iter().filter(|r| r["zone"] == *zone);
                let mut all: Vec<_> = all.cloned().collect();
                for r in &mut all {
                    r.as_object_mut().unwrap().remove("zone");
                }
                let per = number("per_page", 100);
                // Without a cursor the first page is all that is given.
                let from = q("cursor").filter(|c| !c.is_empty());
                let from: usize =
                    from.map_or(0, |c| c.strip_prefix("next +/=").unwrap().parse().unwrap());
                let mut said = good(json!(all.iter().skip(from).take(per).collect::<Vec<_>>()));
                said["result_info"] = json!({});
                if q("cursor").is_some() && from + per < all.len() {
                    said["result_info"]["cursor"] = format!("next +/={}", from + per).into();
                }
                if self.repeats {
                    assert!(self.asked < 50, "it reads for ever");
                    said["result_info"]["cursor"] = "next +/=0".into();
                }
                (200, said)
            }
            ("POST", ["zones", zone, "dns_records"]) => {
                if self
                    .records
                    .iter()
                    .any(|r| r["name"] == body["name"] && r["type"] != "TXT")
                {
                    return no(400, 81053, "a record with that host already exists");
                }
                if body["comment"].as_str().unwrap().chars().count() > 100 {
                    return no(400, 9207, "the comment is too long");
                }
                if self.refuses.as_ref().is_some_and(|n| body["name"] == **n) {
                    return no(400, 9000, "this name is not allowed");
                }
                self.made += 1;
                let mut r = body;
                r["zone"] = (*zone).into();
                r["id"] = format!("{:032x}", self.made).into();
                self.records.push(r.clone());
                (200, good(r))
            }
            ("GET", ["zones", zone, "dns_records", id]) => {
                let is = |r: &&Value| r["zone"] == *zone && r["id"] == *id;
                match self.records.iter().find(is) {
                    Some(r) => (200, good(r.clone())),
                    None => no(404, 81044, "record does not exist"),
                }
            }
            ("DELETE", ["zones", zone, "dns_records", id]) => {
                let is = |r: &Value| r["zone"] == *zone && r["id"] == *id;
                let Some(at) = self.records.iter().position(is) else {
                    return no(404, 81044, "record does not exist");
                };
                if !self.deaf {
                    self.records.remove(at);
                }
                // The papers show no `success` here.
                (200, json!({"result": {"id": id}}))
            }
            ("GET", ["accounts", ACCOUNT, "cfd_tunnel"]) => {
                let gone = q("is_deleted").map(|d| d == "true");
                let id = q("uuid");
                let of = |t: &&Value| {
                    gone.is_none_or(|g| g != t["deleted_at"].is_null())
                        && id.as_ref().is_none_or(|id| t["id"] == **id)
                };
                page(self.tunnels.iter().filter(of).cloned().collect(), 1000)
            }
            ("POST", ["accounts", ACCOUNT, "cfd_tunnel"]) => {
                let name = body["name"].as_str().unwrap();
                assert_eq!(body["config_src"], "local");
                if self
                    .tunnels
                    .iter()
                    .any(|t| t["name"] == name && t["deleted_at"].is_null())
                {
                    return no(409, 1013, "you already have a tunnel with this name");
                }
                self.make_tunnel(name, "inactive");
                (200, good(self.tunnels.last().unwrap().clone()))
            }
            (_, ["accounts", ACCOUNT, "cfd_tunnel", id, more @ ..]) => {
                let is = |t: &&mut Value| t["id"] == *id && t["deleted_at"].is_null();
                let Some(t) = self.tunnels.iter_mut().find(is) else {
                    return no(404, 1003, "tunnel not found");
                };
                match (method, more) {
                    ("GET", ["token"]) => (200, good(format!("key-of-{id}").into())),
                    ("DELETE", []) if t["status"] == "healthy" => {
                        no(400, 1022, "the tunnel has active connections")
                    }
                    ("DELETE", []) => {
                        if !self.deaf {
                            t["deleted_at"] = "2026-12-30T12:00:00Z".into();
                        }
                        (200, good(t.clone()))
                    }
                    _ => no(405, 1000, "no such call"),
                }
            }
            _ => no(404, 7003, "No route for the URI"),
        }
    }
}

fn no(status: u16, code: u32, says: &str) -> (u16, Value) {
    let errors = json!([{"code": code, "message": says}]);
    (
        status,
        json!({"success": false, "errors": errors, "messages": [], "result": null}),
    )
}

fn answer(state: &Mutex<State>, mut request: Request) {
    let mut s = state.lock_ok();
    let method = request.method().to_string();
    let url = format!("http://here{}", request.url());
    let mut text = String::new();
    request.as_reader().read_to_string(&mut text).unwrap();
    let key = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"));
    let known = key.is_some_and(|h| h.value.as_str() == format!("Bearer {KEY}"));

    s.asked += 1;
    if let Some((_, does)) = s.meanwhile.filter(|(at, _)| s.asked == *at) {
        does(&mut s);
    }
    let cut = s.cut.filter(|(at, _)| s.asked >= *at);
    let heard = cut.is_none_or(|(at, done)| done && s.asked == at);
    let (status, said) = match s.only.clone() {
        Some(only) => only,
        None if !known => no(401, 10000, "Authentication error"),
        None if !heard => (502, Value::Null),
        None => {
            let url = ureq::get(&url).request_url().unwrap();
            let pairs = url.query_pairs();
            let q = |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.to_string())
            };
            let path = url.path().strip_prefix("/client/v4/").unwrap();
            if method != "GET" {
                s.writes.push(format!("{method} {path}"));
            }
            let body = serde_json::from_str(&text).unwrap_or_default();
            let path: Vec<_> = path.split('/').collect();
            s.does(&method, &path, &q, body)
        }
    };
    drop(s);
    // Done or not, nobody hears of it.
    let status = if cut.is_some() { 502 } else { status };
    let json = Header::from_bytes("Content-Type", "application/json").unwrap();
    let said = Response::from_string(said.to_string());
    let _ = request.respond(said.with_status_code(status).with_header(json));
}
