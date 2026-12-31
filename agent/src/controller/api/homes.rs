//! The table of what lives where, where the site is in git: root writes it.

use daedalus_controller_core::nodes_file::sha256_hex;

use super::{site_file_outcome, Api, SITE_FILE_VERB};
use crate::api::wire::{self, NodesFileOutcome as O};
use crate::controller::homes::{Write, FILE};

impl Api {
    /// The table of what lives on which computer (controller/homes.rs), into
    /// the site and its git by the same verb. A table that is no table is
    /// refused there too.
    pub fn homes_write(&self, w: &Write<'_>) -> Result<(), String> {
        let payload = serde_json::json!({
            "name": FILE,
            "actor": w.by,
            "summary": w.says,
            "base": w.was.map_or("absent".into(), sha256_hex),
            "sha256": sha256_hex(w.text.as_bytes()),
            "file": w.text,
        });
        let ran = self.root_run(wire::RootRun {
            verb: SITE_FILE_VERB.into(),
            selectors: Default::default(),
            payload: Some(payload.to_string()),
            detach: None,
        });
        let ran = ran.map_err(|e| e.msg)?;
        match site_file_outcome(ran.outcome, &ran.detail).0 {
            O::Committed | O::Unchanged => Ok(()),
            _ => Err(ran.detail),
        }
    }
}
