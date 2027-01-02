//! The sign-in, with the way back pasted by hand.

use std::time::{Duration, Instant};

use super::*;
use crate::controller::cloudflare::sign_in::{Client, SignIn};
use tiny_http::{Response, Server};

/// Cloudflare's end of one sign-in: gives a key, and takes it back.
fn dash() -> (String, Arc<Mutex<Vec<String>>>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let at = format!("http://{}", server.server_addr());
    let heard = Arc::<Mutex<Vec<String>>>::default();
    let tell = heard.clone();
    std::thread::spawn(move || {
        for asked in server.incoming_requests() {
            tell.lock().unwrap().push(asked.url().into());
            let key =
                serde_json::json!({"access_token": KEY, "token_type": "bearer", "expires_in": 600});
            let _ = asked.respond(Response::from_string(key.to_string()));
        }
    });
    (at, heard)
}

fn until(h: &Home, is: impl Fn(&SignedIn, &Option<String>) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let (now, error, _) = h.all.sign.stands();
        if is(&now, &error) {
            return;
        }
        assert!(Instant::now() < end, "{now:?} {error:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_browser_elsewhere_signs_in_by_the_address_it_was_sent_to() {
    let h = home();
    let (dash, heard) = dash();
    let client = Client {
        id: "client-1",
        rights: "one two",
    };
    let sign_in = SignIn::at(&dash, 0, &client, &h.dir).unwrap();
    let asked = ureq::get(&sign_in.page).request_url().unwrap();
    let of = |k: &str| {
        let pairs = asked.query_pairs();
        pairs.iter().find(|(n, _)| *n == k).unwrap().1.to_string()
    };
    let (back, state) = (of("redirect_uri"), of("state"));
    // What a page reads of it has no half that is secret.
    let at = h.at.cloudflare();
    let one = Mutex::new(Some(at));
    h.all
        .sign
        .follow(sign_in, move |key| {
            drop(key);
            one.lock().unwrap().take().unwrap()
        })
        .unwrap();
    until(&h, |now, _| matches!(now, SignedIn::Going { .. }));
    // Of another sign-in, no address at all, and of another port: said, and it goes on.
    let elsewhere = format!("http://127.0.0.1:1/callback?code=c&state={state}");
    for wrong in [
        format!("{back}?code=c&state=other"),
        "photos".into(),
        elsewhere,
    ] {
        h.all.sign.paste(wrong);
        until(&h, |now, error| {
            matches!(now, SignedIn::Going { .. }) && error.is_some()
        });
    }
    assert!(heard.lock().unwrap().is_empty());
    h.all.sign.paste(format!(" {back}?code=c&state={state}\n"));
    until(&h, |now, _| matches!(now, SignedIn::In(_)));
    let SignedIn::In(allowed) = h.all.sign.stands().0 else {
        panic!()
    };
    assert_eq!(allowed.account_of("example.com").unwrap().name, "Somebody");
    h.all.sign.end();
    assert_eq!(h.all.sign.stands().0, SignedIn::Out);
}

#[test]
fn a_sign_in_that_a_crash_left_open_is_said_until_it_is_read() {
    let mut h = home();
    std::fs::write(h.dir.join("cloudflare-sign-in-x"), "").unwrap();
    for _ in 0..2 {
        h.starts_again("this");
        assert!(h.all.sign.stands().2.is_some());
    }
    h.all.sign.read();
    h.starts_again("this");
    assert_eq!(h.all.sign.stands().2, None);
}
