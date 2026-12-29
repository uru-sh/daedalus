//! The version a program says it is.

pub use daedalus_pins::version::{newer, valid};

/// The version in what a program said to its version question: the first word
/// that is one, wherever it stands ("codex-cli 0.180.0", "t3 v0.1.17",
/// "2.1.358 (Claude Code)").
pub fn said(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ','))
        .map(|w| w.strip_prefix('v').unwrap_or(w))
        .find(|w| {
            valid(w)
                && w.split('.').count() >= 2
                && w.split('.')
                    .take(2)
                    .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_read_out_of_what_each_program_says() {
        // As the three programs of today answered, each on this box.
        for (text, v) in [
            ("2.1.358 (Claude Code)\n", "2.1.358"),
            ("codex-cli 0.180.0\n", "0.180.0"),
            (
                "WARNING: proceeding, even though we could not create PATH aliases\ncodex-cli 0.180.0\n",
                "0.180.0",
            ),
            ("t3 v0.1.17\n", "0.1.17"),
        ] {
            assert_eq!(said(text).as_deref(), Some(v));
        }
        for text in ["", "no such command", "error: line 3.", "usage: x [1]"] {
            assert_eq!(said(text), None, "{text}");
        }
    }
}
