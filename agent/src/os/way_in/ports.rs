//! The wall on a Mac: by port, with `sandbox-exec`.
//!
//! Its language knows no addresses: a host is `*` or `localhost`. So
//! `cloudflared` gets out to port 7844, to name servers and to the front's
//! socket, and to nothing else; not to the Mac itself. **What stays open**: a
//! device at home that listens on port 7844, and the home's name server.
//!
//! Apple calls `sandbox-exec` deprecated and its language is written down
//! nowhere. If either goes, nothing is started: the program can be started only
//! by it, and what is inside looks at the wall first (wall.rs).

use std::path::Path;

pub const BY: &str = "/usr/bin/sandbox-exec";

/// What is said last counts.
pub fn profile(door: &Path) -> String {
    let door = door.display().to_string();
    let door = door.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "(version 1)\n\
         (allow default)\n\
         (deny network*)\n\
         ; The tunnel, and names: some it asks of the system, some of the name server.\n\
         (allow network-outbound (remote ip \"*:7844\"))\n\
         (allow network-outbound (remote udp \"*:53\"))\n\
         (allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n\
         (deny network-outbound (remote ip \"localhost:*\"))\n\
         ; The front, and no other socket.\n\
         (allow network-outbound (literal \"{door}\"))\n\
         ; What it hears, and its page of numbers, without which it does not start.\n\
         (allow network-bind (local ip \"*:*\"))\n\
         (allow network-inbound (local udp \"*:*\"))\n\
         (allow network-inbound (local tcp \"localhost:*\"))\n"
    )
}

/// The job's whole line: inside the wall the agent looks at it, and then
/// becomes the program.
pub fn command(profile: &Path, agent: &Path, program: &Path, words: Vec<String>) -> Vec<String> {
    let path = |p: &Path| p.display().to_string();
    let mut all: Vec<String> = [BY, "-f", &path(profile), &path(agent), "way-in-wall"]
        .map(String::from)
        .to_vec();
    all.push(path(program));
    all.extend(words);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_only_to_the_tunnel_names_and_the_front() {
        let text = profile(Path::new("/Library/a \"b\"/tunnel.sock"));
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with(';')).collect();
        let out: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|l| l.starts_with("(allow network-outbound"))
            .collect();
        assert_eq!(
            out,
            [
                r#"(allow network-outbound (remote ip "*:7844"))"#,
                r#"(allow network-outbound (remote udp "*:53"))"#,
                r#"(allow network-outbound (literal "/private/var/run/mDNSResponder"))"#,
                r#"(allow network-outbound (literal "/Library/a \"b\"/tunnel.sock"))"#,
            ]
        );
        let at = |l: &str| lines.iter().position(|x| *x == l).unwrap();
        // The last word counts: all is closed before anything is opened, and
        // this Mac is closed after the ports are.
        assert!(at("(deny network*)") < at(out[0]));
        assert!(at("(deny network*)") > at("(allow default)"));
        assert!(at(r#"(deny network-outbound (remote ip "localhost:*"))"#) > at(out[1]));
        assert!(!text.contains("(allow network*") && !text.contains("(allow network-outbound)"));
    }

    #[test]
    fn nothing_starts_but_through_the_wall_and_the_look_at_it() {
        let words = vec!["tunnel".to_string(), "run".into()];
        let all = command(
            Path::new("/p/wall.sb"),
            Path::new("/p/agent"),
            Path::new("/p/way-in"),
            words,
        );
        assert_eq!(
            all.join(" "),
            "/usr/bin/sandbox-exec -f /p/wall.sb /p/agent way-in-wall /p/way-in tunnel run"
        );
    }
}
