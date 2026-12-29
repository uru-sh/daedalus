//! `src/still.c` as a library of its own, for the processes that sleep.

fn main() {
    println!("cargo:rerun-if-changed=src/still.c");
    let out = std::env::var("OUT_DIR").unwrap() + "/still.so";
    let made = std::process::Command::new("cc")
        .args(["-O2", "-shared", "-fPIC", "-o", &out, "src/still.c"])
        .status();
    assert!(made.unwrap().success(), "still.c");
    println!("cargo:rustc-env=STILL={out}");
}
