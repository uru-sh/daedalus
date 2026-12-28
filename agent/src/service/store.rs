//! A store that cannot be opened must not prevent agent links or recovery.
use daedalus_store::Store;
use std::path::PathBuf;

pub(super) fn open() -> Option<Store> {
    let file = PathBuf::from(std::env::var_os("DAEDALUS_CONTROLLER_STORE")?);
    let store = match Store::open(&file) {
        Ok(db) => db,
        Err(error) => {
            tracing::error!(%error, "controller store unavailable");
            return None;
        }
    };
    tracing::info!("controller store ready");
    Some(store)
}
