//! Who may have it deleted, and what is asked of them first (left.rs).
use super::super::tests::*;
use super::*;
use crate::api::wire::DesiredState;
use crate::controller::link::{DesiredEntry, Limits, Registry};
use crate::link::wire::{NodeKind, Policy};

const PATH: &str = "/access/api/left/delete";
const KEY: [u8; 32] = [7; 32];

fn says(registry: &Registry, sample: &str) {
    let text = include_str!("../../fixtures/where-files-go.json");
    let all: serde_json::Value = serde_json::from_str(text).unwrap();
    let libraries = serde_json::from_value(all[sample]["libraries"].clone()).unwrap();
    registry.says_apps(
        KEY,
        ContainersReport {
            on: true,
            libraries,
            ..Default::default()
        },
    );
}

#[tokio::test]
async fn deleting_for_good_asks_the_name_and_the_password() {
    let mut f = fixture("left", ORIGIN);
    let registry = Arc::new(Registry::new(Arc::default(), Limits::default()));
    let web = Arc::get_mut(&mut f.web).unwrap();
    Arc::get_mut(&mut web.access).unwrap().registry = Some(registry.clone());
    let id = daedalus_core::identity::node_id_of(&KEY);
    registry.set_desired(vec![DesiredEntry {
        id: id.clone(),
        public_key: KEY,
        state: DesiredState::Approved,
        policy: Policy::default(),
        kind: NodeKind::Agent,
        name: Some("attic".into()),
        offer_lemonade: false,
        alert_link: true,
    }]);
    says(&registry, "deleted, and its library stayed");
    let (owner, member) = an_owner_and_a_member(&f);
    let ask = |app: &str, name: &str, password: &str| json!({"computer": id, "app": app, "folder": "library", "name": name, "password": password});
    let good = ask("photos", "Photos", PW);
    let refusal = |status: u16, word: &str| (status, json!(word));
    let says_no = |cookie: Option<String>, body: Value| {
        let web = f.web.clone();
        async move { outcome(&web, cookie.as_deref(), PATH, body).await }
    };
    let owner = Some(owner);
    assert_eq!(
        says_no(None, good.clone()).await,
        refusal(401, "signed-out")
    );
    assert_eq!(
        says_no(Some(member), good.clone()).await,
        refusal(403, "forbidden")
    );
    let foreign = "https://elsewhere.invalid";
    let foreign = post(HOST, foreign, PATH, owner.as_deref(), good.clone());
    assert_eq!(send(f.web.clone(), foreign).await.status(), 403);

    // What is not there, by its name or by a path.
    for app in ["films", "../photos", "/var/lib"] {
        let said = says_no(owner.clone(), ask(app, "Photos", PW)).await;
        assert_eq!(said, refusal(409, "stays"), "{app}");
    }
    let mut elsewhere = good.clone();
    elsewhere["computer"] = json!("nobody");
    assert_eq!(
        says_no(owner.clone(), elsewhere).await,
        refusal(409, "stays")
    );
    for name in ["", "photos", "Films"] {
        let said = says_no(owner.clone(), ask("photos", name, PW)).await;
        assert_eq!(said, refusal(400, "name"), "{name}");
    }
    assert_eq!(
        says_no(owner.clone(), ask("photos", "Photos", "not it")).await,
        refusal(403, "password")
    );
    // All of it right: the computer is asked, and this one is off.
    let res = post(HOST, ORIGIN, PATH, owner.as_deref(), good.clone());
    let res = send(f.web.clone(), res).await;
    assert_eq!(res.status(), 409);
    assert!(text(res).await.contains("asleep or off"));

    // Its app is there again: the password is not even looked at.
    says(&registry, "a Mac");
    let said = says_no(owner, ask("photos", "Photos", "not it")).await;
    assert_eq!(said, refusal(409, "stays"));
}
