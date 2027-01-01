//! The computers that joined with an older agent.

use super::*;

/// A server, listening.
fn home(seed: u8) -> Ctl {
    let (id, events) = (id(seed), events());
    let registry = Arc::new(Registry::new(Arc::clone(&events), fast()));
    let listener = listen("127.0.0.1:0".parse().unwrap(), &id, Arc::clone(&registry)).unwrap();
    Ctl {
        id,
        registry,
        listener,
        events,
    }
}

/// What a 0.46 or 0.47 agent reads of `hello`'s answer, as it was written then.
#[derive(serde::Deserialize)]
struct WelcomeBefore {
    proto: u32,
    node_id: String,
    state: NodeState,
    controller: ControllerId,
    policy: Option<crate::link::wire::Policy>,
}

#[test]
fn a_computer_that_joined_with_an_older_agent_is_served_as_before() {
    let ctl = home(210);
    let nid = id(211);
    approve(&ctl.registry, &nid, claude_policy());
    let client = ltls::Client::new(&nid).unwrap();
    let sock = TcpStream::connect(ctl.listener.local_addr).unwrap();
    let mut t = client
        .connect(sock, pin_of(&ctl.id), Duration::from_secs(5))
        .unwrap();
    // 0.47's own words.
    t.send(&format!(
        concat!(
            r#"{{"id":1,"m":"hello","p":{{"proto":1,"node_id":"{}","agent_version":"0.47.0","#,
            r#""os":"macos","arch":"aarch64","hostname":"Mac","mac":null,"lan_ip":null,"#,
            r#""facts":{{"os_name":"macOS","os_version":"27.0","cpu":"M4","memory_bytes":64}},"#,
            r#""capabilities":["claude.remote_control"],"telemetry":"full"}}}}"#
        ),
        nid.node_id()
    ))
    .unwrap();
    let line = loop {
        if let ltls::Recv::Line(l) = t.recv().unwrap() {
            break String::from_utf8(l).unwrap();
        }
    };
    let v: serde_json::Value = serde_json::from_str(&line).unwrap();
    let w: WelcomeBefore = serde_json::from_value(v["ok"].clone()).unwrap();
    assert_eq!((w.proto, w.state), (PROTO, NodeState::Approved));
    assert_eq!(w.node_id, nid.node_id());
    assert_eq!(w.controller.fingerprint, ctl.id.fingerprint());
    assert!(w.policy.unwrap().claude_remote_control);
    let heard = ctl
        .registry
        .get(&nid.node_id(), true)
        .unwrap()
        .hello
        .unwrap();
    assert_eq!(heard.offers, ["remote-control"]);
}

/// The real thing: `OLD_AGENT` names a released binary of before 0.52, which
/// joins this server from a config.toml of its own, and starts again from what
/// an update to this release and back left.
#[test]
#[ignore = "needs OLD_AGENT, a released agent"]
fn a_released_older_agent_joins_and_comes_back() {
    let old = std::env::var("OLD_AGENT").unwrap();
    let ctl = home(214);
    let (addr, pin) = (ctl.listener.local_addr.to_string(), ctl.id.fingerprint());
    let dir = scratch("released");
    let file = dir.join("config.toml");
    std::fs::write(
        &file,
        format!(
            "controller_address = \"{addr}\"\ncontroller_pin = \"{pin}\"\nupdates = \"report\"\n"
        ),
    )
    .unwrap();
    let mut key = None;
    for turn in 0..2 {
        let mut child = std::process::Command::new(&old)
            .arg("serve")
            .env("DAEDALUS_AGENT_DATA_DIR", &dir)
            .spawn()
            .unwrap();
        wait_for("it to come", 20, || {
            ctl.registry.list().iter().any(|n| n.connected)
        });
        let n = ctl
            .registry
            .list()
            .into_iter()
            .find(|n| n.connected)
            .unwrap();
        println!(
            "{} is {:?}",
            n.agent_version.as_deref().unwrap_or("?"),
            n.state
        );
        let bytes: [u8; 32] = hex::decode(&n.public_key).unwrap().try_into().unwrap();
        if turn == 0 {
            assert_eq!(n.state, NodeState::Pending);
            ctl.registry.set_desired(vec![DesiredEntry {
                id: n.id.clone(),
                public_key: bytes,
                ..entry(&id(1), DesiredState::Approved, claude_policy())
            }]);
        } else {
            assert_eq!(key, Some(bytes));
        }
        key = Some(bytes);
        wait_for("its report", 20, || {
            ctl.registry.metrics().contains("daedalus_agent_link_up")
                && ctl
                    .registry
                    .list()
                    .iter()
                    .any(|n| n.connected && n.state == NodeState::Approved)
        });
        child.kill().unwrap();
        child.wait().unwrap();
        wait_for("it to go", 20, || {
            !ctl.registry.list().iter().any(|n| n.connected)
        });
        let heard = ctl.registry.get(&n.id, true).unwrap().hello.unwrap();
        assert!(heard.offers("models") && heard.offers("inventory"));
        // This release was there for a moment, and went back.
        crate::node::moved::files(&file).unwrap();
        crate::core::config::load_at(&file).unwrap();
        crate::node::moved::back(&file, file.parent().unwrap()).unwrap();
    }
}

/// A home that `uru` made, its server back at a release that is not the bridge: whoever
/// belongs is served, and a stranger is not.
#[test]
fn a_server_that_went_back_serves_who_belongs() {
    use crate::called::{pretend, NEW, OLD};
    let (dir, server, nid) = (scratch("went-back"), id(212), id(213));
    let serves = |went| {
        pretend(went);
        let keys = Arc::new(Keys::fixed(&server).unwrap());
        let who = Arc::new(crate::controller::who::Home::open(&dir, keys));
        let registry = Registry::new(events(), fast()).with_who(who);
        registry.refresh_who().unwrap();
        assert!(crate::who::load(&dir).unwrap().unwrap().is_new());
        approve(&registry, &nid, claude_policy());
        assert!(registry.may_speak(nid.public_key().as_bytes()));
        assert!(!registry.may_speak(id(214).public_key().as_bytes()));
    };
    serves(&NEW);
    serves(&OLD);
    serves(&NEW);
    std::fs::remove_dir_all(&dir).unwrap();
}
