//! Daedalus taken off a Windows computer (remove/): what Windows holds of it.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::time::Duration;

use windows_service::service::{Service, ServiceAccess, ServiceState};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

use super::service::{kill_trays, system_command, RUN_KEY};
use crate::called::{here, Called};
use crate::remove::wipe::Why;
use crate::remove::{list, System};

pub struct Leaving;

impl System for Leaving {
    fn gone(&mut self, id: &str, _keep: bool) -> Result<(), Why> {
        match id {
            // The new one first: while the old one hands over, it would take the turn.
            list::JOBS => here()
                .iter()
                .rev()
                .try_for_each(|c| service_gone(c))
                .map_err(|e| format!("{e:#}")),
            "registry" => here().iter().try_for_each(|c| unlisted(c)),
            // The window, then the Claude it started: it would start it again.
            list::WINDOW_OPEN => {
                here().iter().for_each(|c| kill_trays(c));
                super::jobs::stop_every_users_jobs();
                Ok(())
            }
            _ => Err(format!("nothing here removes {id}")),
        }
        .map_err(Why::Failed)
    }

    fn program(&mut self, file: &Path) -> Option<Result<(), String>> {
        let me = std::fs::canonicalize(std::env::current_exe().ok()?).ok()?;
        (std::fs::canonicalize(file).ok()? == me).then(|| later(file))
    }
}

/// Stopped and deleted. One that is not registered is that already.
pub(super) fn service_gone(c: &Called) -> anyhow::Result<()> {
    use anyhow::Context;
    let Some(service) = stopped(c)? else {
        return Ok(());
    };
    service.delete().context("deleting the service")
}

/// The service, once it has stopped; None where there is none.
pub(super) fn stopped(c: &Called) -> anyhow::Result<Option<Service>> {
    use anyhow::{bail, Context};
    /// ERROR_SERVICE_DOES_NOT_EXIST.
    const NOT_THERE: i32 = 1060;
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .context("opening the Service Control Manager: run this from an administrator shell")?;
    let access = ServiceAccess::QUERY_STATUS
        | ServiceAccess::START
        | ServiceAccess::STOP
        | ServiceAccess::DELETE;
    let service = match manager.open_service(c.service, access) {
        Ok(s) => s,
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(NOT_THERE) => {
            return Ok(None)
        }
        Err(e) => {
            return Err(e).context("opening the service: run this from an administrator shell")
        }
    };
    let is = || -> anyhow::Result<bool> {
        Ok(service.query_status()?.current_state == ServiceState::Stopped)
    };
    if !is()? {
        let _ = service.stop();
        for _ in 0..80 {
            if is()? {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        if !is()? {
            bail!("the service did not stop");
        }
    }
    Ok(Some(service))
}

/// Its window is started at a logon.
pub(super) fn listed(c: &Called) -> bool {
    system_command("reg.exe", &["query", RUN_KEY, "/v", c.window]).is_ok()
}

pub(super) fn unlisted(c: &Called) -> Result<(), String> {
    let _ = system_command("reg.exe", &["delete", RUN_KEY, "/v", c.window, "/f"]);
    match listed(c) {
        true => Err(format!("{} is still in {RUN_KEY}", c.window)),
        false => Ok(()),
    }
}

/// The program that runs this cannot remove its own file: Windows' command
/// line does, once this has ended, and then the folder if nothing is in it.
fn later(file: &Path) -> Result<(), String> {
    /// CREATE_NO_WINDOW.
    const HIDDEN: u32 = 0x0800_0000;
    let line = crate::remove::windows_later(&file.display().to_string())
        .ok_or_else(|| format!("{} has a name that is not safe to hand on", file.display()))?;
    let cmd = super::system_tool("cmd.exe").ok_or("no cmd.exe")?;
    let root = file.ancestors().last().unwrap_or(file);
    std::process::Command::new(cmd)
        .raw_arg(line)
        // Not in the folder that is to go.
        .current_dir(root)
        .creation_flags(HIDDEN)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}
