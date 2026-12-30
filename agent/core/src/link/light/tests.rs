//! A light node and a home that says what a test wants.

use super::*;
use crate::link::tls::{server_config, Tls};
use crate::link::wire::RotateParams;
use std::net::TcpListener;
use std::sync::mpsc;

fn id(n: u8) -> Identity {
    Identity::from_seed([n; 32])
}

fn hello() -> Hello {
    Hello {
        agent_version: "1.0.0".into(),
        os: "ios".into(),
        arch: "aarch64".into(),
        hostname: "Santiago’s iPhone".into(),
        capabilities: vec![wire::Capability::TelemetryMinimal],
        telemetry: wire::TelemetryLevel::Minimal,
        ..Hello::default()
    }
}

fn fast() -> Cadence {
    Cadence {
        heartbeat: Duration::from_millis(200),
        dead_after: Duration::from_secs(3),
        push_every: Duration::from_millis(600),
        backoff_min: Duration::from_millis(50),
        backoff_max: Duration::from_millis(200),
    }
}

fn store() -> Arc<dyn Store> {
    Arc::new(crate::net::home::Memory::default())
}

/// A controller that admits one connection at `state`, sends `after`
/// once `hello` is answered, and hands back every line it reads.
fn controller(
    ctl: &Identity,
    state: NodeState,
    after: Vec<String>,
) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let cfg = server_config(ctl).unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok((sock, _)) = listener.accept() {
            let Ok(mut t) = Tls::server(sock, cfg.clone(), Duration::from_secs(5)) else {
                continue;
            };
            let mut welcomed = false;
            loop {
                match t.recv() {
                    Ok(Recv::Line(l)) => {
                        let text = String::from_utf8(l.clone()).unwrap();
                        if let (false, Ok(Incoming::Request(r))) = (welcomed, Incoming::parse(&l)) {
                            let h: Hello = serde_json::from_value(r.p).unwrap();
                            let w = Welcome {
                                proto: wire::PROTO,
                                node_id: h.node_id.clone(),
                                state,
                                controller: ControllerId {
                                    version: "0.30.0".into(),
                                    hostname: "box".into(),
                                    fingerprint: String::new(),
                                },
                                policy: None,
                                pairing: None,
                                app_url: None,
                                phone_line: false,
                                jobs: vec![],
                            };
                            t.send(&serde_json::to_string(&Response::ok(r.id, &w)).unwrap())
                                .unwrap();
                            for line in &after {
                                t.send(line).unwrap();
                            }
                            welcomed = true;
                        }
                        if tx.send(text).is_err() {
                            return;
                        }
                    }
                    Ok(Recv::Idle) => {}
                    _ => break,
                }
            }
        }
    });
    (addr, rx)
}

fn next(rx: &mpsc::Receiver<String>, what: &str) -> String {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let line = rx
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .unwrap_or_else(|_| panic!("no {what}"));
        // These homes are of before: they end the link at that question.
        assert!(!line.contains("\"m\":\"line\""), "{line}");
        if line.contains(what) {
            return line;
        }
    }
}

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < until, "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn start(link: &Arc<Light>) -> (Shutdown, std::thread::JoinHandle<()>) {
    let stop = Shutdown::new();
    let t = {
        let (link, stop) = (Arc::clone(link), stop.clone());
        std::thread::spawn(move || link.run(&stop))
    };
    (stop, t)
}

#[test]
fn an_approved_light_node_says_hello_and_pushes_what_it_is_handed() {
    let (ctl, me) = (id(200), id(1));
    let pin = digest(ctl.public_key().as_bytes());
    // A command, which a light node refuses, rides behind the welcome.
    let command = wire::request(
        7,
        name::COMMAND,
        &serde_json::json!({"command": "check_update"}),
    );
    let (addr, rx) = controller(&ctl, NodeState::Approved, vec![command]);
    let link = Light::new(&me, Dialer::Direct, addr, pin, hello(), store())
        .unwrap()
        .with_cadence(fast());
    // Handed before the link is up: pushed once it is.
    // With a watch beside it: the document goes as it was handed, whole.
    let watch = serde_json::json!([{"kind": "watch", "model": "Watch7,5",
        "os_version": "26.1", "battery": {"percent": 64.0, "charging": false}}]);
    link.report(&serde_json::json!({
        "sampled_at": "t0", "battery": {"percent": 80.0}, "accessories": watch
    }))
    .unwrap();
    let (stop, thread) = start(&link);
    let h: Value = serde_json::from_str(&next(&rx, "\"hello\"")).unwrap();
    assert_eq!(h["p"]["node_id"], me.node_id());
    assert_eq!(h["p"]["kind"], "light");
    assert_eq!(h["p"]["os"], "ios");
    assert_eq!(
        h["p"]["capabilities"],
        serde_json::json!(["telemetry.minimal"])
    );
    let status: Value = serde_json::from_str(&next(&rx, "\"e\":\"status\"")).unwrap();
    assert_eq!(status["p"]["os"], "ios");
    assert_eq!(status["p"]["version"], "1.0.0");
    let first: Value = serde_json::from_str(&next(&rx, "\"e\":\"telemetry\"")).unwrap();
    assert_eq!(first["p"]["sampled_at"], "t0");
    assert_eq!(first["p"]["accessories"], watch);
    let refusal = next(&rx, "\"id\":7");
    assert!(refusal.contains("\"unsupported\""), "{refusal}");
    wait_for("approved", || {
        link.status().state == Some(LinkState::Approved)
    });
    let s = link.status();
    assert!(s.connected);
    assert_eq!(s.controller.unwrap().hostname, "box");
    assert_eq!(s.pin, format_fingerprint(&pin));
    // The same document again on the cadence, a new one at once.
    assert!(next(&rx, "\"e\":\"telemetry\"").contains("\"t0\""));
    link.report(&serde_json::json!({"sampled_at": "t1"}))
        .unwrap();
    assert!(next(&rx, "\"e\":\"telemetry\"").contains("\"t1\""));
    assert!(next(&rx, "\"hb\"").contains("hb"));
    // Not an object, or past a line: refused, and nothing is sent.
    assert!(link.report(&serde_json::json!([1])).is_err());
    assert!(link
        .report(&serde_json::json!({"x": "y".repeat(MAX_LINE)}))
        .is_err());
    stop.stop();
    thread.join().unwrap();
    assert!(!link.status().connected);
}

#[test]
fn a_pending_light_node_waits_and_is_upgraded_in_place() {
    let (ctl, me) = (id(200), id(2));
    let pin = digest(ctl.public_key().as_bytes());
    let approve = wire::event(
        name::STATE,
        &StateEvent {
            state: NodeState::Approved,
        },
    );
    // Pending first: nothing but heartbeats.
    let (addr, rx) = controller(&ctl, NodeState::Pending, vec![]);
    let link = Light::new(&me, Dialer::Direct, addr, pin, hello(), store())
        .unwrap()
        .with_cadence(fast());
    link.report(&serde_json::json!({"sampled_at": "t0"}))
        .unwrap();
    let (stop, thread) = start(&link);
    next(&rx, "\"hello\"");
    wait_for("pending", || {
        link.status().state == Some(LinkState::Pending)
    });
    next(&rx, "\"hb\"");
    next(&rx, "\"hb\"");
    assert!(rx.try_iter().all(|l| !l.contains("\"e\":\"telemetry\"")));
    stop.stop();
    thread.join().unwrap();

    // Approved on the open connection: the document goes up.
    let (addr, rx) = controller(&ctl, NodeState::Pending, vec![approve]);
    let link = Light::new(&me, Dialer::Direct, addr, pin, hello(), store())
        .unwrap()
        .with_cadence(fast());
    link.report(&serde_json::json!({"sampled_at": "t0"}))
        .unwrap();
    let (stop, thread) = start(&link);
    next(&rx, "\"e\":\"telemetry\"");
    assert_eq!(link.status().state, Some(LinkState::Approved));
    stop.stop();
    thread.join().unwrap();
}

#[test]
fn another_key_is_refused_a_revocation_is_said_and_a_rotation_re_pins() {
    let (ctl, other, me) = (id(200), id(201), id(3));
    let pin = digest(ctl.public_key().as_bytes());
    // The controller proves another key than the pin.
    let (addr, _rx) = controller(&other, NodeState::Approved, vec![]);
    let link = Light::new(&me, Dialer::Direct, addr, pin, hello(), store())
        .unwrap()
        .with_cadence(fast());
    let (stop, thread) = start(&link);
    wait_for("key-changed", || {
        link.status().state == Some(LinkState::KeyChanged)
    });
    assert!(link
        .status()
        .error
        .unwrap()
        .contains("controller key changed"));
    stop.stop();
    thread.join().unwrap();

    // Revoked on an open connection.
    let revoke = wire::event(
        name::STATE,
        &StateEvent {
            state: NodeState::Revoked,
        },
    );
    let (addr, _rx) = controller(&ctl, NodeState::Approved, vec![revoke]);
    let link = Light::new(&me, Dialer::Direct, addr, pin, hello(), store())
        .unwrap()
        .with_cadence(fast());
    let (stop, thread) = start(&link);
    wait_for("revoked", || {
        link.status().state == Some(LinkState::Revoked)
    });
    stop.stop();
    thread.join().unwrap();

    // A rotation the trusted key signed moves the pin; one another key
    // signed does not.
    let new = *other.public_key().as_bytes();
    let rotate = |signer: &Identity, rid: u64| {
        wire::request(
            rid,
            name::ROTATE,
            &RotateParams {
                new_public_key: hex::encode(new),
                signature: hex::encode(signer.sign_rotation(&new)),
            },
        )
    };
    let (addr, rx) = controller(&ctl, NodeState::Approved, vec![rotate(&me, 8)]);
    let link = Light::new(&me, Dialer::Direct, addr, pin, hello(), store())
        .unwrap()
        .with_cadence(fast());
    let (stop, thread) = start(&link);
    assert!(next(&rx, "\"id\":8").contains("\"forbidden\""));
    assert_eq!(link.status().pin, format_fingerprint(&pin));
    stop.stop();
    thread.join().unwrap();

    let (addr, rx) = controller(&ctl, NodeState::Approved, vec![rotate(&ctl, 9)]);
    let link = Light::new(&me, Dialer::Direct, addr, pin, hello(), store())
        .unwrap()
        .with_cadence(fast());
    let (stop, thread) = start(&link);
    assert!(next(&rx, "\"id\":9").contains("\"accepted\":true"));
    wait_for("re-pinned", || {
        link.status().pin == format_fingerprint(&digest(&new))
    });
    stop.stop();
    thread.join().unwrap();
}

#[test]
fn a_hello_out_of_bounds_makes_no_link() {
    let mut h = hello();
    h.os = "i os".into();
    assert!(Light::new(
        &id(4),
        Dialer::Direct,
        "127.0.0.1:1".into(),
        [0; 32],
        h,
        store()
    )
    .is_err());
}
