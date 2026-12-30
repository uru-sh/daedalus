use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{json, Value};

use super::look::look;
use super::plan::{leads_to, mark, Want};
use super::{Cloudflare, Key, No, Settled};
use pretend::{zone, Pretend, ACCOUNT, KEY};

pub(super) mod pretend;

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|n| n.to_string()).collect()
}

fn settle(at: Cloudflare, tunnel: Option<&str>, all: &[&str]) -> Result<Settled, No> {
    at.settle(&Want {
        account: ACCOUNT,
        computer: "mini",
        tunnel,
        names: &names(all),
    })
}

/// Records that are not ours, each for its own reason.
fn foreign(at: &Pretend, tunnel: &str) -> Vec<Value> {
    let other = "00000000-0000-4000-8000-ffffffffffff";
    vec![
        at.record('b', "A", "home.example.com", "192.0.2.1", ""),
        at.record('b', "CNAME", "blog.example.com", "pages.example.net", ""),
        // Our mark, another tunnel.
        at.record(
            'b',
            "CNAME",
            "films.example.com",
            &leads_to(other),
            &mark(other),
        ),
        // Our tunnel, no mark; and the mark of another tunnel.
        at.record('b', "CNAME", "hand.example.com", &leads_to(tunnel), ""),
        at.record(
            'b',
            "CNAME",
            "odd.example.com",
            &leads_to(tunnel),
            &mark(other),
        ),
        // Our mark, on something else.
        at.record('b', "TXT", "note.example.com", "hello", &mark(tunnel)),
        at.record(
            'b',
            "CNAME",
            "moved.example.com",
            "pages.example.net",
            &mark(tunnel),
        ),
    ]
}

#[test]
fn a_name_is_made_marked_and_made_once() {
    let at = Pretend::new();
    let first = settle(at.cloudflare(), None, &["photos.example.com"]).unwrap();
    let tunnel = first.tunnel.unwrap();
    assert_eq!(*tunnel.key, format!("key-of-{}", tunnel.id));
    assert_eq!(
        at.stands(),
        (
            vec!["photos.example.com".into()],
            vec!["daedalus-mini".into()]
        )
    );
    let made = &at.records()[0];
    assert_eq!(made["type"], "CNAME");
    assert_eq!(made["proxied"], true);
    assert_eq!(made["content"], format!("{}.cfargotunnel.com", tunnel.id));
    assert_eq!(
        made["comment"],
        format!("Made by Daedalus, tunnel {}", tunnel.id)
    );

    let wrote = at.state.lock().unwrap().writes.len();
    let again = settle(at.cloudflare(), Some(&tunnel.id), &["photos.example.com"]).unwrap();
    assert_eq!(again.tunnel.unwrap().id, tunnel.id);
    assert_eq!(at.state.lock().unwrap().writes.len(), wrote);
}

#[test]
fn a_foreign_record_survives_everything() {
    let at = Pretend::new();
    let id = at.tunnel("daedalus-mini", "down");
    let all = foreign(&at, &id);
    let on_them: Vec<_> = all.iter().map(|r| r["name"].as_str().unwrap()).collect();
    let wants: [&[&str]; 4] = [
        &["photos.example.com"],
        &on_them,
        &["photos.example.com"],
        &[],
    ];
    for want in wants {
        let done = settle(at.cloudflare(), Some(&id), want).unwrap();
        for r in &all {
            assert!(at.has(r), "{r} after {want:?}");
        }
        if want == on_them {
            let left: Vec<_> = done.left.iter().map(|l| l.name.as_str()).collect();
            // The two that lead here already do what is wanted.
            assert_eq!(
                left,
                [
                    "blog.example.com",
                    "films.example.com",
                    "home.example.com",
                    "moved.example.com",
                    "note.example.com"
                ]
            );
            assert_eq!(
                done.left[0].why,
                "blog.example.com is used by something else. Choose another name."
            );
            assert!(done.left[1]
                .why
                .contains("another tunnel that Daedalus made"));
        }
    }
    // Ours came and went, and nothing but ours was written to.
    assert_eq!(at.records(), all);
    // Two names of others lead to the tunnel, so it is still there.
    assert_eq!(at.stands().1, ["daedalus-mini"]);
}

#[test]
fn a_taken_name_makes_no_tunnel_and_stops_no_other_name() {
    let at = Pretend::new();
    let taken = at.record('b', "A", "photos.example.com", "192.0.2.1", "");
    let done = settle(at.cloudflare(), None, &["photos.example.com"]).unwrap();
    assert!(done.tunnel.is_none() && done.left.len() == 1);
    assert_eq!(at.stands().1.len(), 0);

    let done = settle(
        at.cloudflare(),
        None,
        &["photos.example.com", "b.example.com"],
    )
    .unwrap();
    assert!(done.tunnel.is_some() && done.left.len() == 1);
    assert_eq!(at.stands().0, ["b.example.com"]);
    assert!(at.has(&taken));
}

#[test]
fn a_run_cut_off_anywhere_is_finished_by_the_next() {
    let (before, after): (&[&str], &[&str]) =
        (&["a.example.com"], &["b.example.com", "c.example.org"]);
    // From nothing; from one set of names to another; and to none.
    for (from, to) in [(&[][..], after), (before, after), (after, &[][..])] {
        for done in [false, true] {
            for cut in 1.. {
                let at = Pretend::new();
                at.domain('c', "example.org", "active");
                let theirs = at.record('b', "A", "home.example.com", "192.0.2.1", "");
                let known = settle(at.cloudflare(), None, from).unwrap();
                let known = known.tunnel.map(|t| t.id);
                {
                    let mut s = at.state.lock().unwrap();
                    (s.asked, s.cut) = (0, Some((cut, done)));
                }
                let first = settle(at.cloudflare(), known.as_deref(), to);
                at.state.lock().unwrap().cut = None;
                let whole = first.is_ok();
                if !whole {
                    assert_eq!(first.err(), Some(No::NoAnswer));
                    // The home knows no more than before.
                    settle(at.cloudflare(), known.as_deref(), to).unwrap();
                }
                let tunnels = usize::from(!to.is_empty());
                let (names, there) = at.stands();
                assert_eq!(
                    (&names[..], there.len()),
                    (
                        &to.iter().map(|n| n.to_string()).collect::<Vec<_>>()[..],
                        tunnels
                    ),
                    "cut at {cut}"
                );
                assert!(at.has(&theirs));
                if whole {
                    assert!(cut > 5, "{cut} requests are not a whole change");
                    break;
                }
            }
        }
    }
}

#[test]
fn records_are_read_to_the_end() {
    let at = Pretend::new();
    let id = at.tunnel("daedalus-mini", "down");
    for n in 0..1203 {
        at.record('b', "A", &format!("n{n}.example.com"), "192.0.2.1", "");
    }
    at.record('b', "CNAME", "old.example.com", &leads_to(&id), &mark(&id));
    let taken = at.record('b', "A", "photos.example.com", "192.0.2.1", "");
    let done = settle(at.cloudflare(), Some(&id), &["photos.example.com"]).unwrap();
    assert_eq!(done.left.len(), 1);
    assert_eq!(at.stands().0.len(), 0);
    assert!(at.has(&taken) && at.records().len() == 1204);
}

#[test]
fn domains_are_read_to_the_end() {
    let at = Pretend::new();
    for n in 0..99 {
        at.domain('d', &format!("d{n:02}.example"), "active");
    }
    let all = at.cloudflare().domains().unwrap();
    assert_eq!(all.len(), 100);
    assert_eq!(
        (all[99].name.as_str(), all[99].account.as_str()),
        ("example.com", ACCOUNT)
    );
    assert_eq!(all[99].id, zone('b'));
}

#[test]
fn the_last_name_of_every_domain_takes_the_tunnel_along() {
    let at = Pretend::new();
    at.domain('c', "example.org", "active");
    let two = ["a.example.com", "b.example.org"];
    let id = settle(at.cloudflare(), None, &two)
        .unwrap()
        .tunnel
        .unwrap()
        .id;
    settle(at.cloudflare(), Some(&id), &two[1..]).unwrap();
    assert_eq!(
        at.stands(),
        (vec!["b.example.org".into()], vec!["daedalus-mini".into()])
    );

    // Cloudflare keeps a tunnel that is running. The name is gone all the same.
    at.state.lock().unwrap().tunnels[0]["status"] = "healthy".into();
    let no = settle(at.cloudflare(), Some(&id), &[]).err().unwrap();
    assert!(no
        .to_string()
        .starts_with("The names are gone, and the tunnel is still there."));
    assert_eq!(at.stands(), (vec![], vec!["daedalus-mini".into()]));
    at.state.lock().unwrap().tunnels[0]["status"] = "down".into();
    assert!(settle(at.cloudflare(), Some(&id), &[])
        .unwrap()
        .tunnel
        .is_none());
    assert_eq!(at.stands(), (vec![], vec![]));
}

#[test]
fn a_tunnel_of_somebody_else_is_neither_used_nor_deleted() {
    let at = Pretend::new();
    at.tunnel("daedalus-mini", "down");
    let no = settle(at.cloudflare(), None, &["photos.example.com"]).err();
    assert_eq!(no, Some(No::NotOurTunnel("daedalus-mini".into())));
    settle(at.cloudflare(), None, &[]).unwrap();
    // Known, and with a name that we do not give.
    let hand = at.tunnel("made-by-hand", "down");
    settle(at.cloudflare(), Some(&hand), &[]).unwrap();
    assert_eq!(at.stands().1, ["daedalus-mini", "made-by-hand"]);
    assert!(at.state.lock().unwrap().writes.is_empty());
}

#[test]
fn a_tunnel_deleted_by_hand_is_made_again() {
    let at = Pretend::new();
    let id = settle(at.cloudflare(), None, &["a.example.com"])
        .unwrap()
        .tunnel
        .unwrap()
        .id;
    at.state.lock().unwrap().tunnels[0]["deleted_at"] = "2026-12-30T12:00:00Z".into();
    let done = settle(
        at.cloudflare(),
        Some(&id),
        &["a.example.com", "b.example.com"],
    )
    .unwrap();
    assert_ne!(done.tunnel.unwrap().id, id);
    // Its record leads to another tunnel now, so it is not touched.
    assert!(done.left[0].why.contains("delete the name at Cloudflare"));
}

#[test]
fn a_name_whose_proxy_was_switched_off_is_made_again() {
    let at = Pretend::new();
    let id = settle(at.cloudflare(), None, &["a.example.com"])
        .unwrap()
        .tunnel
        .unwrap()
        .id;
    at.state.lock().unwrap().records[0]["proxied"] = false.into();
    settle(at.cloudflare(), Some(&id), &["a.example.com"]).unwrap();
    assert_eq!(at.records().len(), 1);
    assert_eq!(at.records()[0]["proxied"], true);
}

#[test]
fn a_domain_must_be_there_and_answer() {
    let at = Pretend::new();
    at.domain('c', "new.example", "pending");
    let done = settle(
        at.cloudflare(),
        None,
        &["a.new.example", "a.elsewhere.example"],
    )
    .unwrap();
    assert!(done.left[0].why.contains("not in this Cloudflare account"));
    assert!(done.left[1].why.contains("does not answer for it yet"));
    assert!(done.tunnel.is_none() && at.state.lock().unwrap().writes.is_empty());
}

#[test]
fn each_refusal_has_its_sentence_and_changes_nothing() {
    let at = Pretend::new();
    let wrong = settle(at.with(&"x".repeat(40)), None, &["a.example.com"]).err();
    assert_eq!(wrong, Some(No::SignInOver));
    assert!(No::SignInOver.to_string().ends_with("Sign in again."));
    let said = |status: u16, said: Value| {
        at.state.lock().unwrap().only = Some((status, said));
        settle(at.cloudflare(), None, &["a.example.com"])
            .err()
            .unwrap()
    };
    assert_eq!(said(401, Value::Null), No::SignInOver);
    assert_eq!(said(403, Value::Null), No::NotAllowed);
    assert_eq!(said(429, Value::Null), No::TooMany);
    assert_eq!(said(503, Value::Null), No::NoAnswer);
    // A redirect is not believed, whatever it brings.
    assert_eq!(said(302, json!({"result": []})), No::Odd);
    // An answer without its list is no empty list.
    assert_eq!(said(200, json!({"success": true})), No::Odd);
    // What it says may hold the key it was asked with.
    let echo = json!({"errors": [{"code": 6003, "message": format!("bad header Authorization: Bearer {KEY}")}]});
    let no = said(400, echo).to_string();
    assert!(
        no.starts_with("Cloudflare refused (400): bad header") && !no.contains(KEY),
        "{no}"
    );
    assert!(at.records().is_empty() && at.stands().1.is_empty());
}

#[test]
fn what_is_pasted_must_look_like_a_key() {
    assert!(Key::pasted("  \n").is_err() && Key::pasted("two words").is_err());
    assert!(Key::pasted(&format!(" {KEY}\n")).is_ok());
}

/// A home on NixOS as its own script writes it today: a tunnel made by hand,
/// and a record of the script for each name. Our code must want nothing of it.
#[test]
fn a_home_of_today_would_not_be_changed() {
    let modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nix/modules");
    let mut all = std::fs::read_dir(modules)
        .unwrap()
        .map(|d| d.unwrap().path());
    let script = |d: &std::path::PathBuf| d.join("assets/route-sync.sh").is_file();
    let folder = all.find(script).unwrap();
    let written = std::fs::read_to_string(folder.join("assets/route-sync.sh")).unwrap();
    // The shape made below is the script's own.
    assert!(written.contains(r#"TARGET="${TUNNEL_ID}.cfargotunnel.com""#));
    assert!(written.contains("{type:\"CNAME\",name:$n,content:$c,proxied:true,ttl:1,comment:$m}"));
    let id = folder.file_name().unwrap().to_str().unwrap();
    let nix = std::fs::read_to_string(folder.join(format!("{id}.nix"))).unwrap();
    let (_, comment) = nix.split_once("managedComment = \"").unwrap();
    let (comment, _) = comment.split_once('"').unwrap();

    let at = Pretend::new();
    let tunnel = at.tunnel("home", "healthy");
    let to = format!("{tunnel}.cfargotunnel.com");
    let mut public = BTreeSet::new();
    for n in 0..120 {
        let name = format!("app{n}.example.com");
        at.record('b', "CNAME", &name, &to, comment);
        public.insert(name);
    }
    at.record('b', "A", "box.example.com", "192.0.2.1", "");
    at.record('b', "MX", "example.com", "mail.example.net", "");
    at.record('b', "TXT", "example.com", "v=spf1 -all", "");
    at.record('b', "CNAME", "www.example.com", "pages.example.net", "");
    let before = at.records();
    let seen = |names: &BTreeSet<String>| {
        let want = Want {
            account: ACCOUNT,
            computer: "box",
            tunnel: Some(&tunnel),
            names,
        };
        look(&at.cloudflare(), &want).unwrap()
    };
    let (says, nothing) = seen(&public);
    assert_eq!(
        says,
        "Nothing would change. 120 names lead to the tunnel already.\n"
    );
    assert!(nothing);

    // It does say when there is something, and still only reads.
    public.extend(names(&["new.example.com", "www.example.com"]));
    let (says, nothing) = seen(&public);
    assert_eq!(says, "would make the name new.example.com\nwould leave www.example.com: www.example.com is used by something else. Choose another name.\n");
    assert!(!nothing && at.records() == before);
    assert!(at.state.lock().unwrap().writes.is_empty());
}
