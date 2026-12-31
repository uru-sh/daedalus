use super::super::{Agreed, Files};
use super::{key, Folder};

/// The first stop failed: the home must not hear "it was so already" while the
/// line to Cloudflare stands, and then ask Cloudflare to delete the tunnel.
#[test]
fn none_leads_here_is_agreed_only_once_the_program_has_ended() {
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    let still = || Err("it still runs".to_string());
    for other in [None, Some("bbbb-2222")] {
        files
            .keep("here", "aaaa-1111", &key("aaaa-1111", "b25l"))
            .unwrap();
        for _ in 0..2 {
            files.agree(other, still).unwrap_err();
        }
        files.agree(other, || Ok(())).unwrap();
    }
}

/// Whoever can read a file can hold its lock, and then nothing would close.
#[cfg(unix)]
#[test]
fn nobody_else_can_hold_the_lock() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    // The second time it is there already.
    for _ in 0..2 {
        files.locked(|| Ok(())).unwrap();
        let at = std::fs::metadata(folder.0.join("way-in.lock")).unwrap();
        assert_eq!(at.permissions().mode() & 0o777, 0o600);
    }
}

/// One that was off when its last address was closed hears of it when it is back.
#[test]
fn it_holds_to_what_the_home_says_leads_here() {
    let folder = Folder::new();
    let files = Files::of(&folder.0);
    assert_eq!(files.agree(None, || Ok(())), Ok(Agreed::Same));
    assert_eq!(
        files.agree(Some("aaaa-1111"), || Ok(())),
        Ok(Agreed::NeedsKey)
    );
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
    let keep = || files.keep("here", "aaaa-1111", &key("aaaa-1111", "b25l"));
    keep().unwrap();
    assert_eq!(files.agree(Some("aaaa-1111"), || Ok(())), Ok(Agreed::Same));
    assert!(files.key().exists());
    assert_eq!(files.agree(None, || Ok(())), Ok(Agreed::Closed));
    assert!(!files.key().exists() && files.wanted().is_none());
    keep().unwrap();
    assert_eq!(
        files.agree(Some("bbbb-2222"), || Ok(())),
        Ok(Agreed::NeedsKey)
    );
    assert!(!files.key().exists() && files.wanted().is_none());
}
