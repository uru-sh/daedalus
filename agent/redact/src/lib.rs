//! Credentials cut out of text this program did not write, known by their
//! shape. [`SHAPES`] is the only list: the browser's is generated from it
//! (`src/ts.rs` of the agent), and a host's script asks `daedalus-agent
//! redact`. `cases.json` is what each of them must answer.
//!
//! Apply before any cut: half a token has no shape. A secret without one (a
//! password in a sentence) is not recognised and stays.
#![forbid(unsafe_code)]

use std::io::{self, BufRead, Write};
use std::sync::LazyLock;

use regex_automata::meta::Regex;
use regex_automata::util::captures::Captures;
use regex_automata::util::syntax;
use regex_automata::Input;

/// What stands where a credential was.
pub const MARK: &str = "[redacted]";

/// Terminal escapes, taken out first: a colour code inside a token would end
/// its shape early. CSI (also in its 8-bit form), OSC, any other of two bytes.
pub const ESCAPES: &str =
    r"\x1b\[[0-?]*[ -/]*[@-~]|\x9b[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-_]";

/// One shape: `head` and `tail` stay as they are, `secret` goes.
///
/// Rust and JavaScript both read these, so only what the two write the same
/// way is used, and no groups that capture. The browser's engine goes back on
/// its steps: a shape starts with fixed words or refuses the characters it
/// would read again (`not_after`), and no two repeats in it share a character.
pub struct Shape {
    /// The characters that may not stand before it, as in `[...]`.
    pub not_after: &'static str,
    pub head: &'static str,
    pub secret: &'static str,
    pub tail: &'static str,
    pub any_case: bool,
}

const PLAIN: Shape = Shape {
    not_after: "",
    head: "",
    secret: "",
    tail: "",
    any_case: false,
};

/// Applied one after another, each over the whole text.
pub const SHAPES: &[Shape] = &[
    // A private key, PEM or PGP: to its END, or to the end of the text.
    Shape {
        secret: r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----[\s\S]*?(?:-----END [A-Z0-9 ]*-----|$)",
        ..PLAIN
    },
    // A key whose BEGIN was cut away with what came before.
    Shape {
        secret: r"^[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----",
        ..PLAIN
    },
    // GitHub's.
    Shape {
        secret: "github_pat_[A-Za-z0-9_]+",
        ..PLAIN
    },
    Shape {
        secret: "gh[opusr]_[A-Za-z0-9_]{20,}",
        ..PLAIN
    },
    // A JWT.
    Shape {
        not_after: "A-Za-z0-9_-",
        secret: r"eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]*",
        ..PLAIN
    },
    // OpenAI's and Anthropic's. Not the end of a word: "disk-…" is no key.
    Shape {
        not_after: "A-Za-z0-9",
        secret: "sk-[A-Za-z0-9_-]{16,}",
        ..PLAIN
    },
    // AWS's, Slack's, Google's.
    Shape {
        secret: "AKIA[0-9A-Z]{16}",
        ..PLAIN
    },
    Shape {
        secret: "xox[baprs]-[A-Za-z0-9-]{10,}",
        ..PLAIN
    },
    Shape {
        secret: "AIza[0-9A-Za-z_-]{35}",
        ..PLAIN
    },
    // An installation token in a git address, also with the address encoded.
    Shape {
        head: "x-access-token:",
        secret: r"[^@\s]+",
        ..PLAIN
    },
    Shape {
        head: "x-access-token%3A",
        secret: r"[^@%\s]+",
        any_case: true,
        ..PLAIN
    },
    // A password in an address: up to the last @ before a slash or a space.
    Shape {
        not_after: "A-Za-z0-9+.-",
        head: r"[a-z][a-z0-9+.-]*://[^\s:@/]*:",
        secret: r"[^\s/]+",
        tail: "@",
        any_case: true,
    },
    // A Docker login, as its config.json keeps it.
    Shape {
        head: r#""auth"\s*:\s*""#,
        secret: "[A-Za-z0-9+/=]+",
        tail: "\"",
        ..PLAIN
    },
    // A header and an .npmrc's token, as curl, git and JSON print them, also
    // inside a JSON text. The scheme's word stays when a value follows it.
    Shape {
        head: r#"(?:authorization|_authToken)\\?["']?\s*[:=]\s*\\?["']?(?:(?:basic|bearer|token)\s+)?"#,
        secret: r#"[^\s"'\\,;]+"#,
        any_case: true,
        ..PLAIN
    },
];

impl Shape {
    /// The shape for JavaScript's `RegExp`: `$1` and `$2` are what stays.
    pub fn javascript(&self) -> String {
        let before = match self.not_after {
            "" => String::new(),
            chars => format!("(?<![{chars}])"),
        };
        let Shape {
            head, secret, tail, ..
        } = self;
        format!("{before}({head}){secret}({tail})")
    }

    /// This engine cannot look back, so the character before is part of the
    /// match, outside the groups.
    fn regex(&self) -> Regex {
        let before = match self.not_after {
            "" => String::new(),
            chars => format!("(?:^|[^{chars}])"),
        };
        let Shape {
            head, secret, tail, ..
        } = self;
        Regex::builder()
            .syntax(syntax::Config::new().case_insensitive(self.any_case))
            .build(&format!("{before}(({head}){secret}({tail}))"))
            .expect("a shape is a pattern")
    }
}

static RULES: LazyLock<Vec<(bool, Regex)>> = LazyLock::new(|| {
    SHAPES
        .iter()
        .map(|s| (!s.not_after.is_empty(), s.regex()))
        .collect()
});
static ESCAPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(ESCAPES).expect("a pattern"));
static KEY_BEGINS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----").expect("a pattern")
});
static KEY_ENDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(SHAPES[1].secret).expect("a pattern"));

/// Every credential, replaced; terminal escapes, gone.
pub fn redact(text: &str) -> String {
    let mut text = plain(text);
    for (looks_back, rule) in RULES.iter() {
        if let Some(clean) = apply(&text, rule, *looks_back) {
            text = clean;
        }
    }
    text
}

fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut kept = 0;
    for escape in ESCAPE.find_iter(text) {
        out.push_str(&text[kept..escape.start()]);
        kept = escape.end();
    }
    out.push_str(&text[kept..]);
    out
}

/// None: nothing in it has this shape.
fn apply(text: &str, rule: &Regex, looks_back: bool) -> Option<String> {
    let mut out = String::new();
    let mut found: Captures = rule.create_captures();
    let (mut kept, mut from) = (0, 0);
    loop {
        rule.search_captures(&Input::new(text).range(from..), &mut found);
        let (Some(all), Some(head), Some(tail)) =
            (found.get_group(1), found.get_group(2), found.get_group(3))
        else {
            break;
        };
        out.push_str(&text[kept..head.end]);
        out.push_str(MARK);
        out.push_str(&text[tail.start..tail.end]);
        kept = all.end;
        // What ends this one may be the character before the next.
        from = match text[..kept].char_indices().next_back() {
            Some((at, _)) if looks_back => at,
            _ => kept,
        };
        if kept == text.len() {
            break;
        }
    }
    if kept == 0 {
        return None;
    }
    out.push_str(&text[kept..]);
    Some(out)
}

/// A text as it is being written, line by line: each line goes on at once, and
/// a private key is left out until the line that ends it.
pub fn redact_lines(mut from: impl BufRead, mut to: impl Write) -> io::Result<()> {
    let mut line = Vec::new();
    let mut in_key = false;
    while from.read_until(b'\n', &mut line)? > 0 {
        let text = String::from_utf8_lossy(&line);
        let ended = text.ends_with('\n');
        let text = plain(text.trim_end_matches('\n')).replace('\r', "");
        line.clear();
        if in_key && !KEY_ENDS.is_match(&text) {
            continue;
        }
        let last = |r: &Regex| r.find_iter(&text).last().map(|m| m.end());
        in_key = last(&KEY_BEGINS).is_some_and(|at| !text[at..].contains("-----END "));
        to.write_all(redact(&text).as_bytes())?;
        if ended {
            to.write_all(b"\n")?;
        }
        to.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invented values. `¦` is taken out first, so that no scanner of
    /// secrets stops at this repository.
    #[test]
    fn every_case_is_answered() {
        let cases: Vec<[String; 3]> = serde_json::from_str(include_str!("../cases.json")).unwrap();
        for [what, text, want] in cases {
            let text = text.replace('¦', "");
            assert_eq!(redact(&text), want.replace('¦', ""), "{what}");
            // Line by line it is the same, but for a key's inner lines.
            let mut lines = Vec::new();
            redact_lines(text.as_bytes(), &mut lines).unwrap();
            if !text.contains("PRIVATE KEY") {
                assert_eq!(
                    String::from_utf8(lines).unwrap(),
                    want.replace('¦', ""),
                    "{what}"
                );
            }
        }
    }

    #[test]
    fn a_key_over_many_lines_is_left_out_as_it_is_written() {
        let text = "#5 before\n-----BEGIN RSA PRIVATE KEY-----\nMIIE\nabcd\n\
                    -----END RSA PRIVATE KEY----- after\n#6 next\r\n";
        let mut out = Vec::new();
        redact_lines(text.as_bytes(), &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "#5 before\n[redacted]\n[redacted] after\n#6 next\n"
        );
    }

    #[test]
    fn a_long_hostile_text_takes_no_time() {
        let long = |unit: &str| unit.repeat((1 << 20) / unit.len());
        for text in [
            long("eyJ"),
            long("a."),
            long("authorization: "),
            format!("a://b:{}", long("c")),
            format!("authorization:{}x", long(" ")),
            format!("-----BEGIN PRIVATE KEY-----{}", long("A")),
            long("-----BEGIN "),
        ] {
            let start = std::time::Instant::now();
            redact(&text);
            assert!(start.elapsed().as_secs() < 5, "{:.20}", text);
        }
    }
}
