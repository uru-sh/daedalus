//! A folder under another name in one step.

use std::path::Path;

/// `old` under the name `new`, with a link to it in its place, in one step: at
/// no moment is there nothing at `old`. A disk that cannot exchange two names
/// (an old ZFS) renames alone, and the link is made after.
pub fn rename_and_link(old: &Path, new: &Path) -> std::io::Result<()> {
    // What a cut left of the link below, or a stranger's: never a folder.
    if std::fs::symlink_metadata(new).is_ok_and(|m| m.is_symlink()) {
        std::fs::remove_file(new)?;
    }
    // One with nothing in it hides nothing.
    let _ = std::fs::remove_dir(new);
    if std::fs::symlink_metadata(new).is_ok() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    std::os::unix::fs::symlink(new, new)?;
    crate::util::power_cut();
    exchange(old, new).or_else(|_| {
        std::fs::remove_file(new)?;
        std::fs::rename(old, new)
    })
}

/// Exchange two directory entries in one step.
pub fn exchange(a: &Path, b: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c_path = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes());
    let (a, b) = (c_path(a)?, c_path(b)?);
    // SAFETY: two NUL-terminated paths that outlive the call.
    #[cfg(target_os = "macos")]
    let rc = unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) };
    // SAFETY: as above, relative to nothing (both paths are absolute or the
    // caller's own).
    #[cfg(target_os = "linux")]
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            2 as libc::c_uint, // RENAME_EXCHANGE
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
