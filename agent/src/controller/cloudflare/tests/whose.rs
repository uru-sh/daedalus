//! Whose a tunnel is, and when it goes: the word, the ID that is written down,
//! and a copy of both.

use super::*;

/// Two homes, or two computers of one home, both called `mini`.
#[test]
fn two_of_one_name_share_no_tunnel() {
    let at = Pretend::new();
    let first = settle(&at, None, &["photos.example.com"]).unwrap();
    let mut second = Rows::new(None, &["films.example.com", "photos.example.com"]);
    second.whose = None;
    let left = at.cloudflare().settle(&mut second).done.unwrap();
    assert!(left[0]
        .why
        .contains("leads to another tunnel that Daedalus made"));
    assert!(second.tunnel.is_some() && second.tunnel != first.tunnel);
    assert_eq!(at.stands().0, ["films.example.com", "photos.example.com"]);
    assert_eq!(at.stands().1.len(), 2);

    // The first one's tunnel, written down for the second: nothing is touched,
    // and nothing forgotten.
    let own = second.tunnel.replace(first.tunnel.clone().unwrap());
    let before = (at.records(), at.stands());
    for want in [&["films.example.com"][..], &[]] {
        second.names = names(want);
        let no = at.cloudflare().settle(&mut second).done.unwrap_err();
        assert_eq!(no, No::Another(named()));
        assert_eq!(second.tunnel, first.tunnel);
    }
    assert_eq!((at.records(), at.stands()), before);
    second.tunnel = own;
    let _ = at.cloudflare().settle(&mut second).done.unwrap();
    assert_eq!(
        at.stands(),
        (vec!["photos.example.com".into()], vec![named()])
    );
}

/// The word is the module's to give, once, and the home's to keep.
#[test]
fn the_word_is_written_down_before_a_tunnel_is_made() {
    struct Full;
    impl Home for Full {
        fn want(&mut self, _: Whose) -> Result<Want, String> {
            Err("The disk is full.".into())
        }
        fn write(&mut self, _: Option<&str>) -> Result<(), String> {
            panic!("a tunnel without its word")
        }
        fn keep(&mut self, _: &str, _: &str) -> Result<(), String> {
            panic!("a tunnel without its word")
        }
        fn gone(&mut self) -> Result<(), String> {
            panic!("a home that said nothing")
        }
    }
    let at = Pretend::new();
    let no = at.cloudflare().settle(&mut Full).done.unwrap_err();
    assert_eq!(no.to_string(), "The disk is full.");
    assert_eq!(at.state.lock().unwrap().asked, 0);

    let mut rows = Rows::new(None, &["a.example.com"]);
    rows.whose = None;
    let _ = at.cloudflare().settle(&mut rows).done.unwrap();
    let given = rows.whose.clone().unwrap();
    assert_eq!(at.stands().1, [given.named("mini")]);
    assert_ne!(given, Whose::random());
    // As the settings keep it. What is no word opens nothing: an empty one
    // would be in every name.
    let kept = serde_json::to_value(&given).unwrap();
    assert_eq!(serde_json::from_value::<Whose>(kept).unwrap(), given);
    for odd in ["", "photos", "0123456789ABCDEF", "0123456789abcdef0"] {
        assert!(serde_json::from_value::<Whose>(json!(odd)).is_err());
    }
}

/// Nothing with an old name may be written into somebody's account, and nothing
/// that is there becomes a stranger's by a new one.
#[test]
fn the_products_name_comes_from_names_json() {
    let begins = format!("{}-mini-", daedalus_names::HOME);
    assert!(named().starts_with(&begins));
    for text in [
        include_str!("../plan.rs"),
        include_str!("../../cloudflare.rs"),
    ] {
        let text = text.to_lowercase();
        assert!(!text.contains("\"daedalus") && !text.contains("made by daedalus"));
        assert!(!text.contains("daedalus-"));
    }
    let at = Pretend::new();
    let id = made(&at, &["a.example.com"]);
    {
        let mut s = at.state.lock().unwrap();
        s.tunnels[0]["name"] = "before-mini-0123456789abcdef".into();
        s.records[0]["comment"] =
            format!("Made by Before, tunnel {id}, for 0123456789abcdef").into();
    }
    assert_eq!(settle(&at, Some(&id), &[]).unwrap().left, []);
    assert_eq!(at.stands(), (vec![], vec![]));
}

/// Renamed at Cloudflare it is still the one written down, whatever the name.
#[test]
fn a_renamed_tunnel_is_used_and_never_forgotten() {
    for new in ["my photos", "daedalus-photos"] {
        let at = Pretend::new();
        let id = made(&at, &["a.example.com"]);
        at.state.lock().unwrap().tunnels[0]["name"] = new.into();
        let done = settle(&at, Some(&id), &["a.example.com", "b.example.com"]).unwrap();
        assert_eq!((done.tunnel.as_ref(), done.left), (Some(&id), vec![]));
        assert_eq!(at.stands().1, [new]);
        let done = settle(&at, Some(&id), &[]).unwrap();
        assert_eq!(done.tunnel.as_ref(), Some(&id));
        assert_eq!((done.left.len(), done.left[0].name.as_str()), (1, new));
        assert_eq!(at.stands(), (vec![], vec![new.to_string()]));
        // The person deletes it, as they were told.
        at.state.lock().unwrap().tunnels[0]["deleted_at"] = "2026-12-30T12:00:00Z".into();
        let done = settle(&at, Some(&id), &[]).unwrap();
        assert_eq!((done.tunnel, done.left), (None, vec![]));
    }
}

#[test]
fn a_yes_that_deleted_no_tunnel_is_not_believed() {
    let at = Pretend::new();
    let id = at.tunnel(&named(), "down");
    at.state.lock().unwrap().deaf = true;
    let done = settle(&at, Some(&id), &[]).unwrap();
    assert_eq!(done.tunnel.as_ref(), Some(&id));
    assert!(done.left[0].why.contains("is still there"));
    at.state.lock().unwrap().deaf = false;
    let done = settle(&at, Some(&id), &[]).unwrap();
    assert_eq!((done.tunnel, done.left), (None, vec![]));
}

/// A copy has the first one's word and ID. Before it takes anything, a screen
/// can say what.
#[test]
fn a_copy_of_a_home_can_say_what_it_would_take_away() {
    let at = Pretend::new();
    let id = made(&at, &["a.example.com", "b.example.com"]);
    at.record('b', "A", "home.example.com", "192.0.2.1", "");
    let goes = |all: &[&str]| -> Vec<String> {
        let mut copy = Rows::new(Some(&id), all);
        copy.domains = names(&["example.com"]);
        let plan = at.cloudflare().plan(&copy.want(mini()).unwrap()).unwrap();
        assert!(plan.tunnel.is_some());
        plan.takes_away().into_iter().map(Into::into).collect()
    };
    assert_eq!(goes(&[]), ["a.example.com", "b.example.com", &named()]);
    assert_eq!(goes(&["b.example.com", "c.example.com"]), ["a.example.com"]);
    // Made again is not taken away.
    at.state.lock().unwrap().records[0]["proxied"] = false.into();
    assert!(goes(&["a.example.com", "b.example.com"]).is_empty());
    assert_eq!(at.stands().0.len(), 2);
}

#[test]
fn a_tunnel_no_name_leads_to_is_not_run() {
    let at = Pretend::new();
    let id = at.tunnel(&named(), "down");
    at.record('b', "A", "a.example.com", "192.0.2.1", "");
    let done = settle(&at, Some(&id), &["a.example.com"]).unwrap();
    assert_eq!((done.kept, done.left.len()), (None, 1));
}

#[test]
fn the_last_name_of_every_domain_takes_the_tunnel_along() {
    let at = Pretend::new();
    at.domain('c', "example.org", "active");
    let two = ["a.example.com", "b.example.org"];
    let id = made(&at, &two);
    settle(&at, Some(&id), &two[1..]).unwrap();
    assert_eq!(at.stands(), (vec!["b.example.org".into()], vec![named()]));

    // Cloudflare keeps a tunnel that is running. The name is gone all the same.
    at.state.lock().unwrap().tunnels[0]["status"] = "healthy".into();
    let done = settle(&at, Some(&id), &[]).unwrap();
    assert!(done.left[0]
        .why
        .starts_with("The names are gone, and the tunnel"));
    assert_eq!(at.stands(), (vec![], vec![named()]));
    assert_eq!(done.tunnel.as_ref(), Some(&id));
    at.state.lock().unwrap().tunnels[0]["status"] = "down".into();
    let done = settle(&at, Some(&id), &[]).unwrap();
    assert_eq!((done.tunnel, done.left), (None, vec![]));
    assert_eq!(at.stands(), (vec![], vec![]));
}

#[test]
fn a_tunnel_of_somebody_else_is_neither_used_nor_deleted() {
    let at = Pretend::new();
    at.tunnel("daedalus-mini", "inactive");
    settle(&at, None, &[]).unwrap();
    // Known, and with a name that we do not give.
    let hand = at.tunnel("made-by-hand", "down");
    let done = settle(&at, Some(&hand), &[]).unwrap();
    assert!(done.left[0]
        .why
        .contains("made-by-hand does not have a name that Daedalus gives"));
    assert!(at.state.lock().unwrap().writes.is_empty());
    let done = settle(&at, None, &["photos.example.com"]).unwrap();
    assert!(done.tunnel.is_some_and(|t| t != hand));
    assert_eq!(at.stands().1, ["daedalus-mini", "made-by-hand", &named()]);
}

#[test]
fn a_tunnel_deleted_by_hand_is_made_again() {
    let two = ["a.example.com", "b.example.com"];
    for (want, cut) in [(&two[..], false), (&two[..], true), (&[], false)] {
        let at = Pretend::new();
        let id = made(&at, &["a.example.com"]);
        at.state.lock().unwrap().tunnels[0]["deleted_at"] = "2026-12-30T12:00:00Z".into();
        let mut known = Some(id.clone());
        if cut {
            // The new one is made and written down, and no name yet.
            known = Some(at.tunnel(&named(), "inactive"));
        }
        let done = settle(&at, known.as_deref(), want).unwrap();
        // Its own old record is made anew, or goes.
        assert_eq!(done.left, []);
        assert!(done.tunnel.as_ref() != Some(&id) && done.tunnel.is_none() == want.is_empty());
        assert_eq!(at.stands().0, want);
        let to = done.tunnel.map(|t| leads_to(&t));
        assert!(at
            .records()
            .iter()
            .all(|r| r["content"].as_str() == to.as_deref()));
    }
}
