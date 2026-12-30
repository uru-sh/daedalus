//! The controller's methods as types (wire.rs, from which the browser UI's
//! TypeScript is generated), and what this computer has to offer (`offers`),
//! which its hello tells the home (node/link.rs).

pub mod wire;

use crate::core::allow::Offer;
use crate::core::config::Config;

/// The version of these types, as `system.info` states it.
pub const API_VERSION: u32 = 1;

/// The offers of this computer, by name, whatever its owner lets the home use
/// of them (core/allow.rs). One that keeps the settings runs Claude only where
/// its config says so, and one that nix makes has the rest from nix.
pub fn offers(cfg: &Config) -> Vec<String> {
    let claude = !cfg.keeps_settings() || cfg.controller.claude_remote_control;
    let works = cfg.role().works;
    Offer::all()
        .filter(|o| match o {
            Offer::ClaudeSessions | Offer::RemoteControl => claude,
            _ => works && o.offered(),
        })
        .map(|o| o.name().to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_offers_what_it_has() {
        let offers = |text: &str| offers(&toml::from_str::<Config>(text).unwrap());
        let has = |all: &[String], name: &str| all.iter().any(|o| o == name);
        let node = offers("");
        for name in ["models", "tools", "inventory", "claude-sessions"] {
            assert!(has(&node, name), "{name}");
        }
        assert_eq!(has(&node, "builds"), crate::os::runner::SUPPORTED);

        // A home of its own offers the same, but Claude when it is told to.
        let home = "duties = [\"settings\", \"sign-in\"]\n";
        let on = "[controller]\nclaude_remote_control = true\n";
        let own = offers(home);
        assert!(has(&own, "models") && !has(&own, "remote-control"));
        assert_eq!(offers(&format!("{home}{on}")), node);

        // A server that nix makes.
        let nix = format!("{home}updates = \"nix\"\n");
        assert!(offers(&nix).is_empty());
        let claude = ["claude-sessions", "remote-control"];
        assert_eq!(offers(&format!("{nix}{on}")), claude);
    }
}
