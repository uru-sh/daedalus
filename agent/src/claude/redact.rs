//! The one line of conversation the roster carries, a transcript's last
//! prompt, made safe to leave the machine as far as shape allows: one line,
//! credentials replaced (agent/redact), cut to 160 characters, in that order:
//! a cut first could leave half a token.
//!
//! BEST EFFORT, and nothing more: a secret with no shape — a password, a
//! passphrase, a bare hex string, a sentence about something private — is
//! not recognisable and stays, up to the 160 characters: the trade the
//! operator took.

use crate::telemetry::parse::collapse_ws;

/// The longest a label or a prompt is, in characters, the ellipsis included.
pub const CLAMP: usize = 160;

/// At most `CLAMP` characters: 159 and an ellipsis when longer.
pub fn clamp(s: &str) -> String {
    if s.chars().count() > CLAMP {
        let mut out: String = s.chars().take(CLAMP - 1).collect();
        out.push('…');
        out
    } else {
        s.to_string()
    }
}

/// A prompt as the roster carries it: one line, redacted, clamped.
pub fn prompt(s: &str) -> Option<String> {
    let s = clamp(&redact(&collapse_ws(s)));
    (!s.is_empty()).then_some(s)
}

pub use daedalus_redact::redact;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prompt_is_one_line_redacted_then_cut() {
        assert_eq!(collapse_ws("  fix\n\tthe   build \n"), "fix the build");
        assert_eq!(prompt("   "), None);
        let long = "a".repeat(200);
        let p = prompt(&long).unwrap();
        assert_eq!(p.chars().count(), 160);
        assert!(p.ends_with('…'));
        // Redaction first: a token past the cut is still taken whole.
        let t = format!("{} ghp_{}", "x".repeat(150), "A".repeat(30));
        assert_eq!(
            prompt(&t).unwrap(),
            clamp(&format!("{} [redacted]", "x".repeat(150)))
        );
    }
}
