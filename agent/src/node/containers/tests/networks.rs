//! What an app reaches, on a real podman without root: run by
//! agent/e2e-networks.sh, which gives it one of its own.

use super::*;
use std::process::Command;

/// Says who visits, and keeps every datagram it gets.
const PART: &str = "
import http.server, socket, threading
u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
u.bind(('', 9998))
got = []
def keep():
    while True: got.append(u.recv(99).decode())
threading.Thread(target=keep, daemon=True).start()
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200); self.end_headers(); self.wfile.write(' '.join(got).encode())
http.server.ThreadingHTTPServer(('', 8080), H).serve_forever()
";

pub(super) fn podman(real: &Path, args: &[String]) -> Result<String, String> {
    let out = Command::new(real).args(args).output().unwrap();
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into());
    }
    Err(String::from_utf8_lossy(&out.stderr).into())
}

/// An app of these parts, and whether each says it needs no internet.
fn of(id: &str, parts: &[(&str, bool)]) -> Value {
    let image = std::env::var("E2E_IMAGE").unwrap();
    let run = |shut: bool| {
        let mut run = json!({
            "image": image, "environment": {}, "mounts": [],
            "arguments": ["python3", "-c", PART],
        });
        if shut {
            run["withoutInternet"] = json!(true);
        }
        run
    };
    let runs: BTreeMap<_, _> = parts.iter().map(|(n, shut)| (n, run(*shut))).collect();
    json!({
        "name": id, "icon": "x", "folders": {}, "runs": runs,
        "addresses": {"web": {"run": parts[0].0, "port": 8080, "health": "/"}},
    })
}

struct Real(PathBuf);

impl Real {
    fn ask(&self, words: &[&str]) -> Result<String, String> {
        let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        podman(&self.0, &words)
    }
    fn python(&self, who: &str, code: &str) -> Result<String, String> {
        self.ask(&["exec", who, "python3", "-c", code])
    }
    fn address(&self, who: &str, network: &str) -> String {
        let shape = format!("{{{{(index .NetworkSettings.Networks \"{network}\").IPAddress}}}}");
        let at = self.ask(&["inspect", "--format", &shape, who]).unwrap();
        at.trim().into()
    }
    /// What `to` says it was sent, when `who` can visit it.
    fn visit(&self, who: &str, to: &str) -> Option<String> {
        let code = format!(
            "import urllib.request as r; print(r.urlopen('http://{to}:8080', timeout=3).read().decode())"
        );
        self.python(who, &code).ok()
    }
    fn knows(&self, who: &str, name: &str) -> bool {
        self.python(
            who,
            &format!("import socket; socket.gethostbyname('{name}')"),
        )
        .is_ok()
    }
    fn outside(&self, who: &str) -> bool {
        let at = std::env::var("E2E_OUTSIDE").unwrap();
        let (host, port) = at.split_once(':').unwrap();
        self.python(
            who,
            &format!("import socket; socket.create_connection(('{host}', {port}), 5)"),
        )
        .is_ok()
    }
    fn send(&self, who: &str, to: &str, word: &str) {
        let code = format!(
            "import socket; socket.socket(socket.AF_INET, socket.SOCK_DGRAM).sendto(b'{word}', ('{to}', 9998))"
        );
        // Refused is as good as lost.
        let _ = self.python(who, &code);
    }
}

#[test]
#[ignore = "run by agent/e2e-networks.sh"]
fn a_closed_app_is_alone_on_a_real_podman() {
    let real = Real(std::env::var("E2E_PODMAN").unwrap().into());
    let f = Fake::new();
    f.0.borrow_mut().real = Some(real.0.clone());
    let all = plan(&[
        ("w1712-a", of("w1712-a", &[("web", false)])),
        ("w1712-b", of("w1712-b", &[("web", true), ("side", true)])),
        ("w1712-c", of("w1712-c", &[("web", true), ("fetch", false)])),
    ]);
    run(&f, &all).unwrap();
    let [a, b, side, c, fetch] =
        ["a.web", "b.web", "b.side", "c.web", "c.fetch"].map(|n| format!("daedalus-w1712-{n}"));
    for who in [&a, &b, &side, &c, &fetch] {
        let up = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(200));
            real.visit(who, "127.0.0.1").is_some()
        });
        assert!(up, "{who} does not run");
    }
    let to = |who: &str, app: &str| real.address(who, &format!("daedalus-w1712-{app}"));
    let (at_a, at_b, at_c) = (to(&a, "a"), to(&b, "b.closed"), to(&c, "c.closed"));

    // The internet: only those that did not say no, one beside a closed part too.
    let out: Vec<_> = [&a, &b, &side, &c, &fetch].map(|w| real.outside(w)).into();
    assert_eq!(out, [true, false, false, false, true]);

    // Its own parts, by name and address.
    assert!(real.visit(&side, &at_b).is_some() && real.visit(&fetch, &at_c).is_some());
    assert!(real.visit(&side, &b).is_some() && real.visit(&fetch, &c).is_some());
    // No other app, whichever of the two is closed.
    for (who, name, at) in [
        (&a, &b, &at_b),
        (&a, &c, &at_c),
        (&b, &a, &at_a),
        (&b, &c, &at_c),
        (&fetch, &a, &at_a),
        (&fetch, &b, &at_b),
    ] {
        assert!(
            real.visit(who, at).is_none(),
            "{who} reaches {name} at {at}"
        );
        assert!(!real.knows(who, name), "{who} finds {name}");
    }

    // A datagram needs no answer to do harm.
    let sent = |word: &str| {
        real.send(&a, &at_b, word);
        real.send(&side, &at_b, "own");
        std::thread::sleep(Duration::from_millis(500));
        real.visit(&b, "127.0.0.1").unwrap()
    };
    let got = sent("foreign");
    assert!(got.contains("own") && !got.contains("foreign"), "{got}");
    // What holds it back is the rules, and each look puts them back.
    let rule = |words: &str| {
        let mut all = vec!["unshare", "--rootless-netns", "ip", "rule"];
        all.extend(words.split(' '));
        real.ask(&all).unwrap()
    };
    let have = rule("list");
    for line in have.lines().filter(|l| l.starts_with("1713:")) {
        rule(&format!("del pref {}", line.replacen(":\t", " ", 1)));
    }
    assert!(sent("unheld").contains("unheld"), "the test sees nothing");
    f.runner().keep().unwrap();
    assert!(!sent("again").contains("again"));

    // The app removed: its network and its rule go, the other's stay.
    let left = plan(&[
        ("w1712-a", of("w1712-a", &[("web", false)])),
        ("w1712-c", of("w1712-c", &[("web", true), ("fetch", false)])),
    ]);
    run(&f, &left).unwrap();
    assert!(!real.ask(&["network", "ls"]).unwrap().contains("w1712-b"));
    assert_eq!(rule("list").matches("1713:").count(), 1);
    assert!(real.visit(&fetch, &at_c).is_some() && !real.outside(&c));
}
