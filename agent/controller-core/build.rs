//! The actions the apps bring (../found.rs).
#[path = "../found.rs"]
mod found;

fn main() {
    let list = "const FOUND: &[&[Action]]";
    found::write("../../nix/modules", "actions.rs", list, "{}::ACTIONS", "");
}
