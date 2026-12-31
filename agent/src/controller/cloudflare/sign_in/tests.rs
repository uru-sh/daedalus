use super::*;
use crate::controller::cloudflare::tests::pretend::{Pretend, KEY};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver};
use std::thread;

const SOON: Duration = Duration::from_secs(10);

fn pairs(url: &str) -> BTreeMap<String, String> {
    let url = ureq::get(url).request_url().unwrap();
    let pairs = url.query_pairs().into_iter();
    pairs.map(|(k, v)| (k.into(), v.into())).collect()
}

/// Cloudflare's end: one answer for each request. It gives what it was sent.
fn exchange(
    answers: &[(&'static str, u16, Value)],
) -> (String, Receiver<BTreeMap<String, String>>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let dash = format!("http://{}", server.server_addr());
    let (tell, sent) = channel();
    let answers = answers.to_vec();
    thread::spawn(move || {
        for (path, status, says) in answers {
            let mut asked = server.recv_timeout(SOON).unwrap().unwrap();
            assert_eq!((asked.method().as_str(), asked.url()), ("POST", path));
            let mut form = String::new();
            asked.as_reader().read_to_string(&mut form).unwrap();
            let said = Response::from_string(says.to_string()).with_status_code(status);
            asked.respond(said).unwrap();
            let _ = tell.send(pairs(&format!("http://here/?{form}")));
        }
    });
    (dash, sent)
}

fn not_yet(come: Result<Come, String>) -> SignIn {
    match come {
        Ok(Come::NotYet(sign_in)) => sign_in,
        Ok(Come::In(_)) => panic!("somebody came"),
        Err(why) => panic!("{why}"),
    }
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
    let (dash, sent) = exchange(&[(
        "/oauth2/token",
        200,
        json!({"access_token": KEY, "token_type": "bearer", "expires_in": 3600,
            "refresh_token": "never kept"}),
    )]);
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
    let Come::In(mut key) = sign_in.wait(SOON).unwrap() else {
        panic!("nobody came")
    };
    let (status, says) = page.join().unwrap();
    assert!(status == 200 && says.starts_with("Connected.") && !says.contains(KEY));
    let sent = sent.recv().unwrap();
    assert_eq!(sent["grant_type"], "authorization_code");
    assert_eq!(
        (sent["code"].as_str(), sent["client_id"].as_str()),
        ("a+b/c", "client-1")
    );
    assert_eq!(sent["redirect_uri"], asked["redirect_uri"]);
    assert_eq!(challenge(&sent["code_verifier"]), asked["code_challenge"]);

    let at = Pretend::new();
    assert_eq!(at.with(&key.text).domains().unwrap().len(), 1);
    let _ = key.end();
}

#[test]
fn only_the_one_who_was_sent_can_come_back() {
    let (mut sign_in, asked) = begin("http://127.0.0.1:9");
    let to = &asked["redirect_uri"];
    for wrong in [
        &[("code", "x"), ("state", "guessed")][..],
        &[("code", "x")],
        &[("error", "access_denied")],
    ] {
        let page = back(to, wrong);
        sign_in = not_yet(sign_in.wait(Duration::from_millis(500)));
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
    let (dash, _sent) = exchange(&[(
        "/oauth2/token",
        400,
        json!({"error": "invalid_grant", "error_description": "code expired"}),
    )]);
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
    let port = port.trim_end_matches("/callback").parse::<u16>().unwrap();
    let client = Client {
        id: "c",
        rights: "",
    };
    let no = SignIn::at("http://127.0.0.1:9", port, &client)
        .err()
        .unwrap();
    assert!(no.starts_with(&format!("Port {port} of this computer is in use")));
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

/// Whatever became of the change, and if there was none.
#[test]
fn a_key_from_a_sign_in_is_ended_after_its_change() {
    let gave = json!({"access_token": KEY, "token_type": "bearer", "expires_in": 3600});
    let mut gave_more = gave.clone();
    gave_more["refresh_token"] = "makes-new-ones".into();
    for (gave, ends) in [(gave.clone(), 1), (gave_more, 2)] {
        for (status, change) in [(200, false), (200, true), (400, true)] {
            let mut answers = vec![("/oauth2/token", 200, gave.clone())];
            answers.extend(vec![("/oauth2/revoke", status, Value::Null); ends]);
            let (dash, sent) = exchange(&answers);
            let (sign_in, asked) = begin(&dash);
            let _page = back(
                &asked["redirect_uri"],
                &[("code", "c"), ("state", &asked["state"])],
            );
            let Come::In(mut key) = sign_in.wait(SOON).unwrap() else {
                panic!("nobody came")
            };
            sent.recv().unwrap();
            match change {
                true => {
                    let said = key.end();
                    assert_eq!(said.is_none(), status == 200);
                    if let Some(said) = said {
                        assert!(said.contains("Cloudflare did not end it.") && !said.contains(KEY));
                        assert_eq!(said.contains("after 60 minutes"), ends == 1);
                    }
                }
                false => drop(key),
            }
            let ended: Vec<_> = sent
                .iter()
                .map(|f| (f["token"].clone(), f["client_id"].clone()))
                .collect();
            assert_eq!(ended.len(), ends);
            assert_eq!(ended[ends - 1], (KEY.into(), "client-1".into()));
        }
    }
}

#[test]
fn no_visit_is_taken_after_the_time() {
    let (mut sign_in, asked) = begin("http://127.0.0.1:9");
    let to = &asked["redirect_uri"];
    let _page = back(
        to,
        &[("error", "access_denied"), ("state", &asked["state"])],
    );
    thread::sleep(Duration::from_millis(300));
    sign_in = not_yet(sign_in.wait(Duration::ZERO));
    // And it does not stay open for ever.
    sign_in.until = Instant::now();
    let no = sign_in.wait(SOON).err().unwrap();
    assert!(no.starts_with("Nobody finished this sign-in"));
}

#[test]
fn after_its_answer_the_door_is_shut() {
    let (sign_in, asked) = begin("http://127.0.0.1:9");
    let to = asked["redirect_uri"].clone();
    let page = back(
        &to,
        &[("error", "access_denied"), ("state", &asked["state"])],
    );
    assert!(sign_in.wait(SOON).is_err());
    page.join().unwrap();
    let again = ureq::get(&to).timeout(Duration::from_secs(5)).call();
    assert!(matches!(again, Err(ureq::Error::Transport(_))));
}
