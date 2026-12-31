//! What the way in from the internet (node/front/public.rs, node/way_in/) needs of a
//! Mac and of Linux: whose the tunnel's program is, what is given to it alone, and
//! room for its visits.

use std::path::Path;

use crate::ipc::door::{Allowed, Peer};

/// The account that program runs as, and nothing else does. Nobody else is
/// heard on the socket, root neither.
const ACCOUNT: &str = if cfg!(target_os = "macos") {
    "_uru-tunnel"
} else {
    "uru-tunnel"
};

/// The account of the tunnel's program and nobody else; nobody at all while there
/// is none of that name.
pub fn tunnel_allowed() -> Allowed {
    account_allowed(ACCOUNT)
}

/// Root's own is no such account.
fn account_allowed(name: &str) -> Allowed {
    let uid = uid_of(name).filter(|uid| *uid != 0);
    Allowed {
        peers: uid.into_iter().map(Peer::Uid).collect(),
    }
}

fn uid_of(name: &str) -> Option<u32> {
    let name = std::ffi::CString::new(name).ok()?;
    let mut buf = vec![0 as libc::c_char; 4096];
    // SAFETY: a zeroed passwd is a valid out-parameter; getpwnam_r writes
    // into it and `buf`, both ours and alive for the call, as is `name`.
    let mut pw: libc::passwd = unsafe { std::mem::zeroed() };
    let mut out: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: as above; `out` is null or points at `pw`.
    let rc = unsafe {
        libc::getpwnam_r(
            name.as_ptr(),
            &mut pw,
            buf.as_mut_ptr(),
            buf.len(),
            &mut out,
        )
    };
    (rc == 0 && !out.is_null()).then_some(pw.pw_uid)
}

/// Room for every visit the front takes at once, from the home and from the
/// internet: each holds up to eight files, and a Mac gives a service 256.
pub fn more_files() {
    const FILES: libc::rlim_t = 8192;
    let mut now = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit fills the struct, setrlimit reads it.
    let set = unsafe {
        libc::getrlimit(libc::RLIMIT_NOFILE, &mut now) == 0
            && (now.rlim_cur >= FILES.min(now.rlim_max) || {
                now.rlim_cur = FILES.min(now.rlim_max);
                libc::setrlimit(libc::RLIMIT_NOFILE, &now) == 0
            })
    };
    if !set {
        tracing::warn!("front: this computer gives no room for more visits");
    }
}

/// Names the socket that is at `path` now. One made again there is another,
/// though the system may give it the same number.
pub fn socket_mark(path: &Path) -> Option<String> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let m = std::fs::symlink_metadata(path).ok()?;
    let made = || format!("{}-{}-{}", m.ino(), m.mtime(), m.mtime_nsec());
    m.file_type().is_socket().then(made)
}

/// A file or socket of root's given to one account, and closed to all others.
/// Only for one in a folder that root alone can write in.
pub fn for_one_account(path: &Path, mode: u32, to: (u32, u32)) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let given = || -> std::io::Result<()> {
        if std::fs::symlink_metadata(path)?.is_symlink() {
            return Err(std::io::Error::other("it is a link"));
        }
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
        std::os::unix::fs::lchown(path, Some(to.0), Some(to.1))
    };
    given().map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_that_is_not_there_or_is_root_is_nobody() {
        for name in ["no-such-account", "root", "a\0b"] {
            assert!(account_allowed(name).peers.is_empty(), "{name:?}");
        }
        assert_eq!(account_allowed("daemon").peers, [Peer::Uid(1)]);
    }
}
