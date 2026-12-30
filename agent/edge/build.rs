//! The public datasets the apps read (../found.rs).
#[path = "../found.rs"]
mod found;

fn main() {
    let list = "pub(super) const ALL: &[Datasets]";
    found::write("../../nix/modules", "datasets.rs", list, "{}::DATASETS", "");
}
