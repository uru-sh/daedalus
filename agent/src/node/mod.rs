//! What a machine runs to be one of the box's: the link to the controller
//! (link.rs), its pairing (pair.rs), leaving the box (enroll.rs), its own tunnel
//! (tunnel/), the awake hold (power.rs), the settings it may ask for
//! (settings.rs), the providers it reads (providers/), santree's door
//! (santree.rs), the apps it runs in containers (containers/) and its own
//! updates (update/).

/// What the home says of the addresses on the internet.
pub mod address;
/// An app here asks the models of the home.
pub mod asks;
/// Whether this computer can do what it is asked, before anything is changed.
pub mod checks;
/// The way in from the internet to the apps here.
pub mod way_in;
// Apps from the plan, on a machine with only the agent.
pub mod containers;
// Leaving the box, and a tunnel of this machine's own (tunnel/).
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod enroll;
// Who may open an app, and the way to it.
pub mod front;
/// What this computer has, ours or not.
pub mod inventory;
pub mod link;
/// The home's list, and the loop that makes this computer like it.
pub mod list;
/// What the home asks on the line: an app, or the models here.
pub mod models;
/// The files of an older agent, put into today's words once.
pub mod moved;
/// From the old name to the new one, by itself.
pub mod moving;

pub mod pair;
/// What this machine allows, switched at the machine.
pub mod permit;
pub mod who;
// What each game reader looks at now, for the window (playing.rs).
pub mod playing;
pub mod power;
pub mod providers;
pub mod runners;
#[cfg(unix)]
pub mod santree;
pub mod settings;
pub mod tested;
// The machine's own WireGuard tunnel to the box (macOS and Linux: none on
// Windows in this version).
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod tunnel;
pub mod update;
