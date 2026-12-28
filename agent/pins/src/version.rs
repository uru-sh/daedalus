//! A version as text: what may stand in an address and in a folder's name, and
//! which of two is the newer one.

use std::cmp::Ordering::{self, Equal, Greater, Less};

/// Digits, letters, dots, dashes, underscores and pluses, starting with a
/// digit: nothing that could lead an address or a path elsewhere.
pub fn valid(v: &str) -> bool {
    (1..=128).contains(&v.len())
        && v.starts_with(|c: char| c.is_ascii_digit())
        && !v.contains("..")
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// An image's version: its tag from the first digit on (`v4.0.8`, `jvm-v2.2.2`).
pub fn of_tag(tag: &str) -> Option<&str> {
    let v = &tag[tag.find(|c: char| c.is_ascii_digit())?..];
    valid(v).then_some(v)
}

/// Whether `a` is newer than `b`; None when the two cannot be compared.
pub fn newer(a: &str, b: &str) -> Option<bool> {
    Some(compare(a, b)? == Greater)
}

/// Piece by piece. Numbers count as numbers; a word that means "not yet" is
/// before nothing at all; two other words are two kinds of the same thing
/// (`-slim`, `-alpine`), and neither is newer. `+2` is the same version built
/// a second time.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    let (a, again) = a.split_once('+').unwrap_or((a, "0"));
    let (b, than) = b.split_once('+').unwrap_or((b, "0"));
    let (a, b) = (pieces(a), pieces(b));
    for i in 0..a.len().max(b.len()) {
        match piece(a.get(i).copied(), b.get(i).copied())? {
            Equal => {}
            other => return Some(other),
        }
    }
    if again == than {
        return Some(Equal);
    }
    let count = |n: &str| n.parse::<u64>().ok();
    Some(count(again)?.cmp(&count(than)?))
}

const NOT_YET: [&str; 7] = ["dev", "nightly", "pre", "preview", "alpha", "beta", "rc"];

fn piece(a: Option<&str>, b: Option<&str>) -> Option<Ordering> {
    let number = |p: &str| p.starts_with(|c: char| c.is_ascii_digit());
    let rank = |p: &str| NOT_YET.iter().position(|w| p.eq_ignore_ascii_case(w));
    match (a, b) {
        (Some(a), Some(b)) if a == b => Some(Equal),
        (Some(a), Some(b)) if number(a) && number(b) => {
            let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
            Some(a.len().cmp(&b.len()).then(a.cmp(b)))
        }
        (Some(a), Some(b)) if !number(a) && !number(b) => Some(rank(a)?.cmp(&rank(b)?)),
        (Some(a), _) if number(a) => Some(Greater),
        (_, Some(b)) if number(b) => Some(Less),
        (Some(a), None) => rank(a).map(|_| Less),
        (None, Some(b)) => rank(b).map(|_| Greater),
        _ => Some(Equal),
    }
}

/// `4.8.0-ls355` is 4, 8, 0, ls, 355.
fn pieces(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for word in v.split(['.', '-', '_']) {
        let mut rest = word;
        while let Some(first) = rest.chars().next() {
            let end = rest.find(|c: char| c.is_ascii_digit() != first.is_ascii_digit());
            let (one, more) = rest.split_at(end.unwrap_or(rest.len()));
            out.push(one);
            rest = more;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_leads_nowhere_else() {
        for v in ["2.1.358", "0.180.0-alpha.1", "1.0.0+2", "1.2_3"] {
            assert!(valid(v), "{v}");
        }
        for v in [
            "", "..", "1..2", "1/2", "v1.2", "1.2?x=1", "1.2%2e", "1 2", "../1.2",
        ] {
            assert!(!valid(v), "{v}");
        }
        assert!(!valid(&"1".repeat(129)));
    }

    #[test]
    fn a_tag_says_its_version() {
        for (tag, v) in [
            ("v4.0.8", Some("4.0.8")),
            ("jvm-v2.2.2", Some("2.2.2")),
            ("v4.8.0-ls355", Some("4.8.0-ls355")),
            ("latest", None),
        ] {
            assert_eq!(of_tag(tag), v);
        }
    }

    #[test]
    fn the_newer_of_two_or_none() {
        for (old, new) in [
            ("0.1.9", "0.1.17"),
            ("0.1.17", "2026.1"),
            ("4.8.0-ls355", "4.8.0-ls356"),
            ("4.8.0-ls355", "4.8.1-ls1"),
            ("1.2-ls5", "1.2.1-ls3"),
            ("1.2", "1.2.1"),
            ("1.2.0-rc.1", "1.2.0"),
            ("1.2.0-beta.3", "1.2.0-rc.1"),
            ("1.2.0rc1", "1.2.0rc2"),
            ("3.5.2", "3.5.2+1"),
            ("3.5.2+9", "3.5.2+10"),
            ("3.5.2+9", "3.5.3"),
            ("1.99999999999999999999", "1.100000000000000000000"),
        ] {
            assert_eq!(newer(new, old), Some(true), "{old} {new}");
            assert_eq!(newer(old, new), Some(false), "{old} {new}");
        }
        for (a, b) in [("1.2", "1.2"), ("1.02", "1.2"), ("1.2+0", "1.2")] {
            assert_eq!(compare(a, b), Some(Equal), "{a} {b}");
        }
        for (a, b) in [
            ("0.14.3-slim", "0.14.3"),
            ("3.1-alpine", "3.1-slim"),
            ("1.0+b2", "1.0"),
        ] {
            assert_eq!(newer(a, b), None, "{a} {b}");
            assert_eq!(newer(b, a), None, "{a} {b}");
        }
        // Two kinds of one thing, and yet one is the newer.
        assert_eq!(newer("3.2-alpine", "3.1-slim"), Some(true));
    }
}
