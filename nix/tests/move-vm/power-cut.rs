#[track_caller]
pub(crate) fn power_cut() {
    // The steps of the move alone: write_atomic has its own tests.
    let from = std::panic::Location::caller().file();
    if !from.contains("moving") {
        return;
    }
    let count = std::path::Path::new("/run/test-cut");
    let Ok(left) = std::fs::read_to_string(count) else {
        return;
    };
    let left: u32 = left.trim().parse().unwrap_or(0);
    if left > 1 {
        let _ = std::fs::write(count, (left - 1).to_string());
        return;
    }
    // Who takes the power away stands outside this service's walls.
    let at = std::panic::Location::caller();
    let _ = std::fs::write("/run/test-cut-now.part", format!("{}:{}", at.file(), at.line()));
    let _ = std::fs::rename("/run/test-cut-now.part", "/run/test-cut-now");
    std::thread::sleep(std::time::Duration::from_secs(60));
}
