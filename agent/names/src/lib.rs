//! What Daedalus is called: its programs, its addresses, Apple's identifiers
//! for it, and the release people see. `names.json` is the one place; the
//! Rust reads it here, Nix through nix/lib/names.nix, the screens through the
//! generated `constants.ts`, the website directly. A file that cannot read it
//! (a manifest, a plist, a workflow, a page of prose) is listed in
//! nix/tests/names/places.json, and `nix flake check` compares it.
//!
//! **Two of each.** A name with `new` before it is what it will be (phase 16):
//! 16.9 to 16.12 put it in the place of the old one, and 16.14 leaves one of each.
//! `called` says which of the two this program goes by.
//!
//! **Not here**, because an installed computer looks for them and a new name
//! must not change them on their own: the update feed's product, tag prefix,
//! asset names and signature context (agent/src/node/update/) and the
//! names the link's certificates carry (agent/core/src/link/). The folders an
//! installed agent keeps its data in follow `service`: a new one has to move
//! them.

pub mod called;

include!(concat!(env!("OUT_DIR"), "/names.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_is_two_or_three_numbers() {
        let parts: Vec<&str> = RELEASE.split('.').collect();
        assert!(matches!(parts.len(), 2 | 3), "{RELEASE}");
        for p in parts {
            assert_eq!(p.parse::<u32>().unwrap().to_string(), p, "{RELEASE}");
        }
    }

    #[test]
    fn the_addresses_are_bare() {
        for host in [SITE, MEET, MEETING, NEW_SITE, NEW_MEET, NEW_MEETING] {
            assert!(!host.contains('/') && host.contains('.'), "{host}");
        }
        assert_eq!(REPO.split('/').count(), 2);
    }
}
