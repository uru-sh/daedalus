//! Whom a home asks for its models in the clear. **Goes** with `line/before.rs`.

use super::*;

/// A question to a model goes in the clear to agent 0.50 alone, and never
/// again to one that was newer once (net/SPEC.md, What still goes in the clear).
#[test]
fn only_a_computer_that_never_spoke_the_newer_line_is_asked_in_the_clear() {
    let ctl = controller(fast());
    let nid = id(91);
    let key = nid.public_key().to_bytes();
    assert!(!ctl.registry.in_the_clear(&key), "nobody knows it");
    approve(&ctl.registry, &nid, Default::default());
    let old = |talks: bool| {
        let (t, first) = raw_hello(&ctl, &nid, |h| h.line_talks = talks).unwrap();
        assert!(first.contains(r#""state":"approved""#), "{first}");
        drop(t);
    };
    old(false);
    assert!(ctl.registry.in_the_clear(&key));
    old(true);
    assert!(!ctl.registry.in_the_clear(&key));
    // Agent 0.51 says it in another word.
    let v51 = serde_json::to_string(&hello_of(&Config::default(), &nid, &facts())).unwrap();
    let v51 = v51.replace("line_talks", "line_beats");
    assert!(serde_json::from_str::<Hello>(&v51).unwrap().line_talks);
    // It went back, or somebody says so for it.
    old(false);
    assert!(!ctl.registry.in_the_clear(&key));
}
