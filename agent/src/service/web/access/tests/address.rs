//! The doors that open a way from the internet.
use super::*;

/// An open page, or a session taken from one, opens nothing to the internet.
#[tokio::test]
async fn an_address_on_the_internet_asks_for_the_owner_s_proof_again() {
    let f = fixture("address", ORIGIN);
    let web = &f.web;
    let code = f.people.mint_setup_code(now()).unwrap().unwrap();
    let setup = json!({"code": code, "username": "ana", "password": PW});
    let setup = post(HOST, ORIGIN, "/access/api/setup", None, setup);
    let owner = cookie_of(&send(web.clone(), setup).await).0;
    let add = json!({"username": "ben", "password": PW, "role": "member"});
    let added = outcome(web, Some(&owner), "/access/api/people/add", add).await;
    assert_eq!(added.0, 200);
    let sign = json!({"username": "ben", "password": PW});
    let sign = post(HOST, ORIGIN, "/access/api/sign-in", None, sign);
    let member = cookie_of(&send(web.clone(), sign).await).0;
    let ask = |password: &str| json!({"app": "photos", "label": "photos", "domain": "example.com", "password": password});
    let refusal = |status: u16, word: &str| (status, json!(word));
    for path in ["/access/api/address/show", "/access/api/address/key"] {
        assert_eq!(
            outcome(web, None, path, ask(PW)).await,
            refusal(401, "signed-out")
        );
        assert_eq!(
            outcome(web, Some(&member), path, ask(PW)).await,
            refusal(403, "forbidden")
        );
        assert_eq!(
            outcome(web, Some(&owner), path, ask("")).await,
            refusal(403, "password")
        );
        let foreign = "https://elsewhere.invalid";
        let foreign = post(HOST, foreign, path, Some(&owner), ask(PW));
        assert_eq!(send(web.clone(), foreign).await.status(), 403);
        // As far as the home, which this test has not got.
        assert_eq!(
            outcome(web, Some(&owner), path, ask(PW)).await,
            refusal(409, "address")
        );
    }
}
