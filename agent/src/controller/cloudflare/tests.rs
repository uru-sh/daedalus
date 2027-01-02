use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{json, Value};

use super::look::look;
use super::plan::{leads_to, mark, Left, Step, Want, Whose};
use super::{Home, Key, No};
use pretend::{zone, Pretend, ACCOUNT, KEY};

pub(in crate::controller) mod pretend;
mod whose;

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|n| n.to_string()).collect()
}

fn word(of: &str) -> Whose {
    Whose::try_from(of.to_string()).unwrap()
}

/// The word of the computer `mini`.
fn mini() -> Whose {
    word("0123456789abcdef")
}
fn named() -> String {
    mini().named("mini")
}

/// A home as far as a change asks for it.
struct Rows {
    whose: Option<Whose>,
    tunnel: Option<String>,
    names: BTreeSet<String>,
    domains: BTreeSet<String>,
    /// What a change did here, in order.
    did: Vec<String>,
    kept: Option<String>,
}

impl Rows {
    fn new(tunnel: Option<&str>, all: &[&str]) -> Self {
        Self {
            whose: Some(mini()),
            tunnel: tunnel.map(Into::into),
            names: names(all),
            domains: BTreeSet::new(),
            did: Vec::new(),
            kept: None,
        }
    }
}

impl Home for Rows {
    fn want(&mut self, new: Whose) -> Result<Want, String> {
        Ok(Want {
            account: ACCOUNT.into(),
            computer: "mini".into(),
            whose: self.whose.get_or_insert(new).clone(),
            tunnel: self.tunnel.clone(),
            names: self.names.clone(),
            domains: self.domains.clone(),
        })
    }
    fn write(&mut self, tunnel: Option<&str>) -> Result<(), String> {
        self.tunnel = tunnel.map(Into::into);
        self.did.push("write".into());
        Ok(())
    }
    fn keep(&mut self, tunnel: &str, key: &str) -> Result<(), String> {
        assert_eq!(self.tunnel.as_deref(), Some(tunnel));
        self.kept = Some(key.into());
        self.did.push("keep".into());
        Ok(())
    }
    fn gone(&mut self) -> Result<(), String> {
        self.did.push("gone".into());
        Ok(())
    }
}

struct Done {
    /// Written down after it.
    tunnel: Option<String>,
    /// Handed on to be run.
    kept: Option<String>,
    left: Vec<Left>,
}

/// One change, by a home that knows every domain there is.
fn settle(at: &Pretend, tunnel: Option<&str>, all: &[&str]) -> Result<Done, No> {
    let mut rows = Rows::new(tunnel, all);
    let zones = at.state.lock().unwrap().zones.clone();
    rows.domains = zones
        .iter()
        .map(|z| z["name"].as_str().unwrap().into())
        .collect();
    let left = at.cloudflare().settle(&mut rows).done?;
    Ok(Done {
        tunnel: rows.tunnel,
        kept: rows.kept,
        left,
    })
}

fn made(at: &Pretend, all: &[&str]) -> String {
    settle(at, None, all).unwrap().tunnel.unwrap()
}

/// Whether the plan to close all names has the tunnel in it.
fn tunnel_would_go(at: &Pretend, id: &str, domains: &[&str]) -> bool {
    let mut rows = Rows::new(Some(id), &[]);
    rows.domains = names(domains);
    let plan = at.cloudflare().plan(&rows.want(mini()).unwrap()).unwrap();
    plan.steps
        .iter()
        .any(|s| matches!(s, Step::DeleteTunnel { .. }))
}

/// Records that are not ours, each for its own reason.
fn foreign(at: &Pretend, tunnel: &str) -> Vec<Value> {
    let other = "00000000-0000-4000-8000-ffffffffffff";
    vec![
        at.record('b', "A", "home.example.com", "192.0.2.1", ""),
        at.record('b', "CNAME", "blog.example.com", "pages.example.net", ""),
        // Made by Daedalus for the same computer name in another home.
        at.record(
            'b',
            "CNAME",
            "films.example.com",
            &leads_to(other),
            &mark(other, &word("fedcba9876543210")),
        ),
        // Our tunnel, no mark; and the mark of another tunnel.
        at.record('b', "CNAME", "hand.example.com", &leads_to(tunnel), ""),
        at.record(
            'b',
            "CNAME",
            "odd.example.com",
            &leads_to(tunnel),
            &mark(other, &mini()),
        ),
        // Somebody made it their own.
        at.record(
            'b',
            "CNAME",
            "own.example.com",
            &leads_to(tunnel),
            &format!("Mine. {}", mark(tunnel, &mini())),
        ),
        // Our mark, on something else. This one's words even lead to our tunnel.
        at.record(
            'b',
            "TXT",
            "words.example.com",
            &leads_to(tunnel),
            &mark(tunnel, &mini()),
        ),
        at.record(
            'b',
            "TXT",
            "note.example.com",
            "hello",
            &mark(tunnel, &mini()),
        ),
        at.record(
            'b',
            "CNAME",
            "moved.example.com",
            "pages.example.net",
            &mark(tunnel, &mini()),
        ),
    ]
}

#[test]
fn a_foreign_record_survives_everything() {
    let at = Pretend::new();
    let id = at.tunnel(&named(), "down");
    let all = foreign(&at, &id);
    let on_them: Vec<_> = all.iter().map(|r| r["name"].as_str().unwrap()).collect();
    let wants: [&[&str]; 4] = [
        &["photos.example.com"],
        &on_them,
        &["photos.example.com"],
        &[],
    ];
    for want in wants {
        let done = settle(&at, Some(&id), want).unwrap();
        for r in &all {
            assert!(at.has(r), "{r} after {want:?}");
        }
        if want == on_them {
            let left: Vec<_> = done.left.iter().map(|l| l.name.as_str()).collect();
            // The three that lead here already do what is wanted.
            assert_eq!(
                left,
                [
                    "blog.example.com",
                    "films.example.com",
                    "home.example.com",
                    "moved.example.com",
                    "note.example.com",
                    "words.example.com"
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
    // Three names of others lead to the tunnel, so it is still there.
    assert_eq!(at.stands().1, [named()]);
}

#[test]
fn a_taken_name_makes_no_tunnel_and_stops_no_other_name() {
    let at = Pretend::new();
    let taken = at.record('b', "A", "photos.example.com", "192.0.2.1", "");
    let done = settle(&at, None, &["photos.example.com"]).unwrap();
    assert!(done.tunnel.is_none() && done.left.len() == 1);
    assert_eq!(at.stands().1.len(), 0);

    let done = settle(&at, None, &["photos.example.com", "b.example.com"]).unwrap();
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
                let known = settle(&at, None, from).unwrap();
                let known = known.tunnel;
                {
                    let mut s = at.state.lock().unwrap();
                    (s.asked, s.cut) = (0, Some((cut, done)));
                }
                let first = settle(&at, known.as_deref(), to);
                at.state.lock().unwrap().cut = None;
                let whole = first.is_ok();
                if !whole {
                    assert_eq!(first.err(), Some(No::NoAnswer));
                    // The home knows no more than before.
                    let done = settle(&at, known.as_deref(), to).unwrap();
                    assert_eq!(done.left, []);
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
    let id = at.tunnel(&named(), "down");
    for n in 0..1203 {
        at.record('b', "A", &format!("n{n}.example.com"), "192.0.2.1", "");
    }
    at.record(
        'b',
        "CNAME",
        "old.example.com",
        &leads_to(&id),
        &mark(&id, &mini()),
    );
    let taken = at.record('b', "A", "photos.example.com", "192.0.2.1", "");
    let done = settle(&at, Some(&id), &["photos.example.com"]).unwrap();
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
fn a_name_whose_proxy_was_switched_off_is_made_again() {
    let at = Pretend::new();
    let id = made(&at, &["a.example.com"]);
    at.state.lock().unwrap().records[0]["proxied"] = false.into();
    settle(&at, Some(&id), &["a.example.com"]).unwrap();
    assert_eq!(at.records().len(), 1);
    assert_eq!(at.records()[0]["proxied"], true);
}

#[test]
fn a_domain_must_be_there_and_answer() {
    let at = Pretend::new();
    at.domain('c', "new.example", "pending");
    let done = settle(&at, None, &["a.new.example", "a.elsewhere.example"]).unwrap();
    assert!(done.left[0].why.contains("not in this Cloudflare account"));
    assert!(done.left[1].why.contains("does not answer for it yet"));
    assert!(done.tunnel.is_none() && at.state.lock().unwrap().writes.is_empty());
}

#[test]
fn each_refusal_has_its_sentence_and_changes_nothing() {
    let at = Pretend::new();
    let wrong = at
        .with(&"x".repeat(40))
        .settle(&mut Rows::new(None, &["a.example.com"]))
        .done
        .err();
    assert_eq!(wrong, Some(No::SignInOver));
    assert!(No::SignInOver.to_string().ends_with("Sign in again."));
    let said = |status: u16, said: Value| {
        at.state.lock().unwrap().only = Some((status, said));
        settle(&at, None, &["a.example.com"]).err().unwrap()
    };
    assert_eq!(said(401, Value::Null), No::SignInOver);
    assert_eq!(said(403, Value::Null), No::NotAllowed);
    assert_eq!(said(429, Value::Null), No::TooMany);
    assert_eq!(said(503, Value::Null), No::NoAnswer);
    // A redirect is not believed, whatever it brings.
    assert_eq!(said(302, json!({"result": []})), No::Odd);
    // An answer without its list is no empty list.
    assert_eq!(said(200, json!({"success": true})), No::Odd);
    // A no with the number of a yes.
    let no = json!({"success": false, "errors": [{"message": "not now"}], "result": []});
    assert_eq!(said(200, no), No::Refused(200, "not now".into()));

    // What it says may hold the key it was asked with.
    let echo = json!({"errors": [{"code": 6003, "message": format!("bad header Authorization: Bearer {KEY}")}]});
    let no = said(400, echo).to_string();
    assert!(
        no.starts_with("Cloudflare refused (400): bad header") && !no.contains(KEY),
        "{no}"
    );
    for words in [
        "Invalid access token {}",
        "Bearer {} is not valid",
        "token={}",
    ] {
        let words = words.replace("{}", KEY);
        let no = said(400, json!({"errors": [{"message": words}]})).to_string();
        assert!(
            no.starts_with("Cloudflare refused (400): ") && !no.contains(KEY),
            "{no}"
        );
    }
    // Or another one.
    let other = "somebody-elses-0123456789abcdef";
    let words = format!("bad header Authorization: Bearer {other}");
    let no = said(400, json!({"errors": [{"message": words}]}));
    assert!(!no.to_string().contains(other), "{no}");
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
    let seen = |names: &BTreeSet<String>| look(&at.cloudflare(), ACCOUNT, &tunnel, names.clone());
    let (says, nothing) = seen(&public).unwrap();
    assert_eq!(
        says,
        "Nothing would change. 120 names lead to the tunnel already.\n"
    );
    assert!(nothing);

    // It does say when there is something, and still only reads.
    public.extend(names(&["new.example.com", "www.example.com"]));
    let (says, nothing) = seen(&public).unwrap();
    assert_eq!(says, "would make the name new.example.com\nwould leave www.example.com: www.example.com is used by something else. Choose another name.\n");
    let elsewhere = look(
        &at.cloudflare(),
        ACCOUNT,
        &tunnel.replace("4000", "4001"),
        public,
    );
    assert!(elsewhere
        .unwrap_err()
        .to_string()
        .contains("is not in this account"));
    assert!(!nothing && at.records() == before);
    assert!(at.state.lock().unwrap().writes.is_empty());
}

#[test]
fn a_name_is_made_marked_and_made_once() {
    let at = Pretend::new();
    // A person may type a capital. Cloudflare does not show one.
    let first = settle(&at, None, &["Photos.Example.com"]).unwrap();
    let tunnel = first.tunnel.unwrap();
    assert_eq!(first.kept, Some(format!("key-of-{tunnel}")));
    assert_eq!(
        at.stands(),
        (vec!["photos.example.com".into()], vec![named()])
    );
    let made = &at.records()[0];
    assert_eq!(made["type"], "CNAME");
    assert_eq!(made["proxied"], true);
    assert_eq!(made["content"], format!("{tunnel}.cfargotunnel.com"));
    let by = daedalus_names::PRODUCT;
    let comment = format!("Made by {by}, tunnel {tunnel}, for 0123456789abcdef");
    assert_eq!(made["comment"], comment);

    let wrote = at.state.lock().unwrap().writes.len();
    let again = settle(&at, Some(&tunnel), &["Photos.example.com"]).unwrap();
    assert_eq!(again.tunnel, Some(tunnel));
    assert_eq!(at.state.lock().unwrap().writes.len(), wrote);
}

/// What another hand deleted just before us is gone, and no error.
#[test]
fn what_is_gone_already_is_as_good_as_deleted() {
    // Domains, tunnel, records; then the record is read, and deleted.
    for at_request in [4, 5] {
        let at = Pretend::new();
        let id = made(&at, &["a.example.com", "b.example.com"]);
        {
            let mut s = at.state.lock().unwrap();
            s.asked = 0;
            s.meanwhile = Some((at_request, |s| drop(s.records.remove(1))));
        }
        assert_eq!(settle(&at, Some(&id), &["a.example.com"]).unwrap().left, []);
    }
    // Twice domains, tunnel, records; then the tunnel is deleted.
    let at = Pretend::new();
    let id = at.tunnel(&named(), "down");
    at.state.lock().unwrap().meanwhile = Some((7, |s| {
        s.tunnels[0]["deleted_at"] = "2026-12-30T12:00:00Z".into();
    }));
    let done = settle(&at, Some(&id), &[]).unwrap();
    assert_eq!((done.tunnel, done.left), (None, vec![]));
    let writes = at.state.lock().unwrap().writes.clone();
    assert_eq!(writes.len(), 1, "{writes:?}");
}

#[test]
fn a_domain_of_another_account_is_not_touched() {
    let at = Pretend::new();
    at.domain('c', "example.org", "active");
    {
        let mut s = at.state.lock().unwrap();
        s.zones[1]["account"]["id"] = "c".repeat(32).into();
        s.all_accounts = true;
    }
    let id = at.tunnel(&named(), "down");
    let mark = mark(&id, &mini());
    let there = at.record('c', "CNAME", "a.example.org", &leads_to(&id), &mark);
    let done = settle(&at, Some(&id), &["b.example.org"]).unwrap();
    assert!(done.left[0].why.contains("not in this Cloudflare account"));
    assert_eq!(at.records(), [there]);
}

/// What it calls a domain or a record goes into the address of the next request.
#[test]
fn an_id_of_another_shape_is_not_asked_with() {
    let at = Pretend::new();
    let id = made(&at, &["a.example.com"]);
    at.state.lock().unwrap().records[0]["id"] = "../../accounts".into();
    let done = settle(&at, Some(&id), &["b.example.com"]);
    assert_eq!(done.err(), Some(No::Odd));
    let mut s = at.state.lock().unwrap();
    s.zones[0]["id"] = "../../accounts".into();
    s.asked = 0;
    drop(s);
    assert_eq!(settle(&at, Some(&id), &[]).err(), Some(No::Odd));
    assert_eq!(at.state.lock().unwrap().asked, 1);
}

#[test]
fn a_list_that_never_ends_is_left() {
    let at = Pretend::new();
    at.state.lock().unwrap().repeats = true;
    assert_eq!(settle(&at, None, &["a.example.com"]).err(), Some(No::Odd));
}

/// The first look misses our domain, and the second finds it.
#[test]
fn a_domain_missed_between_two_pages_loses_nothing() {
    let at = Pretend::new();
    at.state.lock().unwrap().zones.clear();
    for n in 0..50 {
        at.domain('d', &format!("d{n:02}.example"), "active");
    }
    at.domain('b', "example.com", "active");
    let id = made(&at, &["a.example.com"]);
    {
        let mut s = at.state.lock().unwrap();
        s.asked = 0;
        s.meanwhile = Some((2, |s| drop(s.zones.remove(0))));
    }
    // This home does not remember in which domains it had names.
    let mut rows = Rows::new(Some(&id), &[]);
    let left = at.cloudflare().settle(&mut rows).done.unwrap();
    assert_eq!((left.len(), left[0].name.as_str()), (1, "a.example.com"));
    assert!(left[0].why.contains("is still at Cloudflare"));
    assert_eq!((rows.tunnel, at.stands().1), (Some(id), vec![named()]));
}

#[test]
fn a_tunnel_changed_to_be_managed_at_cloudflare_is_told() {
    let at = Pretend::new();
    let id = made(&at, &["a.example.com"]);
    at.state.lock().unwrap().tunnels[0]["config_src"] = "cloudflare".into();
    let left = settle(&at, Some(&id), &["a.example.com"]).unwrap().left;
    assert_eq!((left.len(), left[0].name.as_str()), (1, named().as_str()));
    assert!(left[0].why.contains("managed at Cloudflare"));
    // It may go all the same.
    assert_eq!(settle(&at, Some(&id), &[]).unwrap().left, []);
    assert_eq!(at.stands(), (vec![], vec![]));
}

/// A crash there writes no picture of the memory. The unit of a Linux without
/// NixOS has its own test.
#[test]
fn the_controllers_service_leaves_no_picture_of_its_memory() {
    let nix = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nix/stacks/daedalus/controller.nix");
    let nix = std::fs::read_to_string(nix).unwrap();
    let (_, unit) = nix
        .split_once("systemd.services.daedalus-controller = {")
        .unwrap();
    assert!(unit.contains("\n        LimitCORE = 0;\n"));
}

/// Whatever comes after, the home knows which tunnel is its own.
#[test]
fn the_id_is_written_down_before_a_name_is_made() {
    struct Full(Rows);
    impl Home for Full {
        fn want(&mut self, new: Whose) -> Result<Want, String> {
            self.0.want(new)
        }
        fn write(&mut self, _: Option<&str>) -> Result<(), String> {
            Err("The disk is full.".into())
        }
        fn keep(&mut self, _: &str, _: &str) -> Result<(), String> {
            panic!("a tunnel that is not written down")
        }
        fn gone(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    let at = Pretend::new();
    let mut full = Full(Rows::new(None, &["a.example.com"]));
    let no = at.cloudflare().settle(&mut full).done.unwrap_err();
    assert_eq!(no.to_string(), "The disk is full.");
    assert_eq!(at.stands(), (vec![], vec![named()]));

    let mut rows = Rows::new(None, &["a.example.com"]);
    at.cloudflare().settle(&mut rows).done.unwrap();
    assert_eq!(rows.did, ["write", "keep"]);
    rows.names.clear();
    at.cloudflare().settle(&mut rows).done.unwrap();
    assert_eq!(rows.did, ["write", "keep", "gone", "write"]);
    assert_eq!((at.stands(), rows.tunnel), ((vec![], vec![]), None));
}

#[test]
fn a_domain_that_is_not_seen_is_not_empty() {
    let at = Pretend::new();
    at.domain('c', "example.org", "active");
    let id = made(&at, &["a.example.com", "b.example.org"]);
    let hide = |all: &[&str]| {
        at.state.lock().unwrap().hidden = all.iter().map(|d| d.to_string()).collect();
    };
    hide(&["example.org"]);
    assert!(!tunnel_would_go(&at, &id, &["example.com", "example.org"]));
    let unseen = "This sign-in does not see example.org, so a name in it may still lead to this computer. Sign in again and allow that domain too.";
    for want in [&["a.example.com"][..], &[]] {
        let done = settle(&at, Some(&id), want).unwrap();
        assert_eq!(done.left, [Left::new("example.org", unseen)]);
        assert_eq!(done.tunnel.as_ref(), Some(&id));
    }
    assert_eq!(at.stands(), (vec!["b.example.org".into()], vec![named()]));
    // A home that forgot its domains, and a key that sees none.
    hide(&["example.org", "example.com"]);
    let mut rows = Rows::new(Some(&id), &[]);
    let left = at.cloudflare().settle(&mut rows).done.unwrap();
    assert!(left[0].why.contains("sees no domain"));
    assert_eq!(at.stands().1, [named()]);
    hide(&[]);
    // As a person may write it.
    assert!(tunnel_would_go(&at, &id, &["Example.com", "example.org"]));
    assert!(tunnel_would_go(&at, &id, &["example.com", "example.org"]));
    assert_eq!(settle(&at, Some(&id), &[]).unwrap().left, []);
    assert_eq!(at.stands(), (vec![], vec![]));
}

#[test]
fn closed_is_said_only_of_what_is_gone() {
    let at = Pretend::new();
    let id = made(&at, &["a.example.com", "b.example.com"]);
    // Cloudflare says yes, and the name is still there.
    at.state.lock().unwrap().deaf = true;
    for want in [&["a.example.com"][..], &[]] {
        let left = settle(&at, Some(&id), want).unwrap().left;
        let b = left.iter().find(|l| l.name == "b.example.com").unwrap();
        assert!(b.why.contains("is still at Cloudflare"));
        assert_eq!(at.stands().1, [named()]);
    }
    at.state.lock().unwrap().deaf = false;
    // Somebody wrote a comment of their own on it: not ours any more.
    at.state.lock().unwrap().records[1]["comment"] = "my photos".into();
    let theirs = at.records()[1].clone();
    assert!(!tunnel_would_go(&at, &id, &["example.com"]));
    for want in [&["a.example.com"][..], &[]] {
        let left = settle(&at, Some(&id), want).unwrap().left;
        assert_eq!((left.len(), left[0].name.as_str()), (1, "b.example.com"));
        assert!(left[0]
            .why
            .contains("still leads to this computer's tunnel"));
        assert!(at.has(&theirs) && at.stands().1 == [named()]);
    }
}

#[test]
fn a_record_changed_since_the_reading_is_not_deleted() {
    let at = Pretend::new();
    let id = made(&at, &["a.example.com", "b.example.com"]);
    {
        let mut s = at.state.lock().unwrap();
        // Domains, tunnel, records; and then the one that is to go.
        s.asked = 0;
        s.meanwhile = Some((4, |s| s.records[1]["content"] = "pages.example.net".into()));
    }
    assert_eq!(settle(&at, Some(&id), &["a.example.com"]).unwrap().left, []);
    assert_eq!(at.records()[1]["content"], "pages.example.net");
}

/// The second one asks what is wanted only when the first is through.
#[test]
fn one_change_at_a_time() {
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::time::Duration;
    struct Slow(Rows, Sender<()>, Receiver<()>);
    impl Home for Slow {
        fn want(&mut self, new: Whose) -> Result<Want, String> {
            self.1.send(()).unwrap();
            self.2.recv().unwrap();
            self.0.want(new)
        }
        fn write(&mut self, tunnel: Option<&str>) -> Result<(), String> {
            self.0.write(tunnel)
        }
        fn keep(&mut self, tunnel: &str, key: &str) -> Result<(), String> {
            self.0.keep(tunnel, key)
        }
        fn gone(&mut self) -> Result<(), String> {
            self.0.gone()
        }
    }
    let at = Pretend::new();
    std::thread::scope(|all| {
        let start = |name: &str| {
            let (asks, asked) = channel();
            let (go, may) = channel();
            let mut home = Slow(Rows::new(None, &[name]), asks, may);
            let account = at.cloudflare();
            all.spawn(move || account.settle(&mut home).done.unwrap());
            (asked, go)
        };
        let long = Duration::from_secs(20);
        let (first, go_first) = start("a.example.com");
        first.recv_timeout(long).unwrap();
        let (second, go_second) = start("b.example.com");
        go_second.send(()).unwrap();
        assert!(second.recv_timeout(Duration::from_millis(300)).is_err());
        go_first.send(()).unwrap();
        second.recv_timeout(long).unwrap();
    });
}

#[test]
fn one_refused_name_stops_no_other() {
    let at = Pretend::new();
    at.state.lock().unwrap().refuses = Some("a.example.com".into());
    let done = settle(&at, None, &["a.example.com", "b.example.com"]).unwrap();
    assert_eq!(at.stands().0, ["b.example.com"]);
    assert_eq!(done.left.len(), 1);
    assert!(done.left[0].why.contains("this name is not allowed"));
    assert!(done.kept.is_some());
}

#[test]
fn only_one_word_goes_in_front_of_a_domain() {
    let at = Pretend::new();
    let odd = [
        "*.example.com",
        "-a.example.com",
        "a.b.example.com",
        "a_b.example.com",
        "ñ.example.com",
    ];
    let done = settle(&at, None, &odd).unwrap();
    assert_eq!(done.left.len(), odd.len());
    assert!(done
        .left
        .iter()
        .all(|l| l.why.contains("goes one word of the letters")));
    assert!(at.state.lock().unwrap().writes.is_empty());
    let done = settle(&at, None, &["a.example.com."]).unwrap();
    assert_eq!((done.left.len(), at.records().len()), (1, 0));
}
