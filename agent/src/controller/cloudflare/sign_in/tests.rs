use super::*;
use crate::controller::cloudflare::tests::pretend::{Pretend, KEY};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::thread;

const SOON: Duration = Duration::from_secs(10);

fn pairs(url: &str) -> BTreeMap<String, String> {
    let url = ureq::get(url).request_url().unwrap();
    let pairs = url.query_pairs().into_iter();
    pairs.map(|(k, v)| (k.into(), v.into())).collect()
}

/// Cloudflare's end of the exchange, once. It gives what it was sent.
fn exchange(status: u16, says: Value) -> (String, thread::JoinHandle<BTreeMap<String, String>>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let dash = format!("http://{}", server.server_addr());
    let sent = thread::spawn(move || {
        let mut asked = server.recv_timeout(SOON).unwrap().unwrap();
        assert_eq!(
            (asked.method().as_str(), asked.url()),
            ("POST", "/oauth2/token")
        );
        let mut form = String::new();
        asked.as_reader().read_to_string(&mut form).unwrap();
        let said = Response::from_string(says.to_string()).with_status_code(status);
        asked.respond(said).unwrap();
        pairs(&format!("http://here/?{form}"))
    });
    (dash, sent)
}

fn begin(dash: &str) -> (SignIn, BTreeMap<String, String>) {
    let client = Client {
        id: "client-1",
        rights: "one.write two.read",
    };
    let sign_in = SignIn::at(dash, 0, &client).unwrap();
    let asked = pairs(&sign_in.page);
    (sign_in, asked)
}

/// The browser coming back with this; the page it is shown.
fn back(to: &str, with: &[(&str, &str)]) -> thread::JoinHandle<(u16, String)> {
    let visit = ureq::get(to).query_pairs(with.iter().copied());
    thread::spawn(move || {
        let r = match visit.call() {
            Ok(r) | Err(ureq::Error::Status(_, r)) => r,
            Err(e) => panic!("{e}"),
        };
        (r.status(), r.into_string().unwrap())
    })
}

#[test]
fn a_sign_in_gives_a_key_that_works() {
    let (dash, sent) = exchange(
        200,
        json!({"access_token": KEY, "token_type": "bearer", "expires_in": 3600,
            "refresh_token": "never kept"}),
    );
    let (sign_in, asked) = begin(&dash);
    assert!(sign_in.page.starts_with(&format!("{dash}/oauth2/auth?")));
    assert_eq!(asked["response_type"], "code");
    assert_eq!(asked["client_id"], "client-1");
    assert_eq!(asked["scope"], "one.write two.read");
    assert_eq!(asked["code_challenge_method"], "S256");
    // The secret half stays here until the exchange.
    assert!(!sign_in.page.contains(&*sign_in.verifier));

    let page = back(
        &asked["redirect_uri"],
        &[("code", "a+b/c"), ("state", &asked["state"])],
    );
    let key = sign_in.wait(SOON).unwrap().unwrap();
    let (status, says) = page.join().unwrap();
    assert!(status == 200 && says.starts_with("Connected.") && !says.contains(KEY));
    let sent = sent.join().unwrap();
    assert_eq!(sent["grant_type"], "authorization_code");
    assert_eq!(
        (sent["code"].as_str(), sent["client_id"].as_str()),
        ("a+b/c", "client-1")
    );
    assert_eq!(sent["redirect_uri"], asked["redirect_uri"]);
    assert_eq!(challenge(&sent["code_verifier"]), asked["code_challenge"]);

    let at = Pretend::new();
    assert_eq!(at.with(&key.0).domains().unwrap().len(), 1);
}

#[test]
fn only_the_one_who_was_sent_can_come_back() {
    let (sign_in, asked) = begin("http://127.0.0.1:9");
    let to = &asked["redirect_uri"];
    for wrong in [
        &[("code", "x"), ("state", "guessed")][..],
        &[("code", "x")],
        &[("error", "access_denied")],
    ] {
        let page = back(to, wrong);
        assert!(sign_in.wait(Duration::from_millis(500)).unwrap().is_none());
        assert_eq!(page.join().unwrap().0, 404);
    }
    // And it still waits for the right one.
    let page = back(
        to,
        &[("error", "access_denied"), ("state", &asked["state"])],
    );
    let no = sign_in.wait(SOON).err().unwrap();
    assert_eq!(
        no,
        "You did not allow it at Cloudflare. Nothing was changed."
    );
    assert_eq!(page.join().unwrap().1, no);
}

#[test]
fn a_refused_exchange_says_so() {
    let (dash, _sent) = exchange(
        400,
        json!({"error": "invalid_grant", "error_description": "code expired"}),
    );
    let (sign_in, asked) = begin(&dash);
    let _page = back(
        &asked["redirect_uri"],
        &[("code", "old"), ("state", &asked["state"])],
    );
    let no = sign_in.wait(SOON).err().unwrap();
    assert_eq!(
        no,
        "Cloudflare did not finish the sign-in (invalid_grant). Sign in again."
    );
}

#[test]
fn two_at_once_are_told() {
    let (first, _) = begin("http://127.0.0.1:9");
    let port = first.back.rsplit(':').next().unwrap();
    let port = port.trim_end_matches("/callback").parse().unwrap();
    let client = Client {
        id: "c",
        rights: "",
    };
    let no = SignIn::at("http://127.0.0.1:9", port, &client)
        .err()
        .unwrap();
    assert!(no.starts_with("Another sign-in with Cloudflare is open"));
}

/// The pair of RFC 7636, appendix B.
#[test]
fn the_challenge_is_the_standards_own() {
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    assert_eq!(
        challenge(verifier),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}
