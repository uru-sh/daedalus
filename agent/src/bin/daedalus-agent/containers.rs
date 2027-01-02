//! `containers …`: this machine's switch for apps, and what is asked of them
//! at the machine (node/containers/). The service does the work; this waits
//! for it.

use anyhow::{bail, Context, Result};
use daedalus_agent::core::{config, status::StatusDocument};
use daedalus_agent::ipc::local::{call, LocalRequest};
use daedalus_agent::ipc::local::{AppParams, NetworkParams, PlanParams, SwitchParams, UndoParams};
use daedalus_agent::node::containers::{ContainersReport, PlaceAsk, RemoveAsk};

pub fn run(args: &[String]) -> Result<()> {
    config::load_for_user()?;
    let look = || -> Result<ContainersReport> {
        let doc: StatusDocument = call(&LocalRequest::Status)?;
        doc.containers
            .context("this agent runs no apps here (not on Windows, and not on the home computer)")
    };
    let wait = |done: &dyn Fn(&ContainersReport) -> bool| -> Result<ContainersReport> {
        loop {
            let r = look()?;
            if done(&r) {
                return Ok(r);
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    };
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let id: u32 = match words[..] {
        ["on" | "off"] => {
            let on = words[0] == "on";
            call::<serde_json::Value>(&LocalRequest::ContainersSwitch(SwitchParams { on }))?;
            let r = wait(&|r| r.on == on && r.doing.is_none())?;
            if let Some(why) = r.problem {
                bail!("{why}");
            }
            println!(
                "{}",
                if on {
                    "on: this computer can run apps for your home"
                } else {
                    "off: the apps are gone from this computer, their folders are kept"
                }
            );
            return Ok(());
        }
        ["network", app, on @ ("on" | "off")] => {
            let (app, on) = (app.to_string(), on == "on");
            call::<serde_json::Value>(&LocalRequest::FrontNetwork(NetworkParams { app, on }))?;
            println!(
                "{}",
                match on {
                    true => "on: anyone on your home network can open it now, without signing in",
                    false => "off: only your computers and phones open it",
                }
            );
            return Ok(());
        }
        ["remove-all"] => bail!(
            "this removes every app and all they kept, for good. If that is meant: containers remove-all --sure"
        ),
        ["remove", app] | ["remove", app, "keep-data" | "everything"] => {
            let (app, data) = (app.to_string(), words.get(2).map(|w| *w == "everything"));
            call(&LocalRequest::ContainersApp(RemoveAsk { app, data }))?
        }
        ["remove-all", "--sure"] => {
            call::<serde_json::Value>(&LocalRequest::ContainersRemove)?;
            let r = wait(&|r| !r.on && r.doing.is_none())?;
            if let Some(why) = r.problem {
                bail!("{why}");
            }
            println!("removed: the apps and all they kept are gone from this computer");
            return Ok(());
        }
        ["status"] => {
            println!("{}", serde_json::to_string_pretty(&look()?)?);
            return Ok(());
        }
        ["check" | "apply", file] => {
            let text = std::fs::read_to_string(file).with_context(|| file.to_string())?;
            let plan = serde_json::from_str(&text).with_context(|| file.to_string())?;
            let ask = PlanParams { plan, apply: words[0] == "apply" };
            call(&LocalRequest::ContainersPlan(Box::new(ask)))?
        }
        ["undo", app] | ["undo", app, "with-copy"] => {
            let (app, copy) = (app.to_string(), words.len() > 2);
            call(&LocalRequest::ContainersUndo(UndoParams {app, copy}))?
        }
        ["update", app] => {
            if let Some(said) = look()?.copy_first(app) {
                println!("{said}");
            }
            call(&LocalRequest::ContainersUpdate(AppParams { app: app.into() }))?
        }
        ["other", app] => call(&LocalRequest::ContainersOther(AppParams { app: app.into() }))?,
        ["place", app, folder] | ["place", app, folder, _] => {
            let at = words.get(3).map(|at| at.to_string());
            let (app, folder) = (app.to_string(), folder.to_string());
            call(&LocalRequest::ContainersPlace(PlaceAsk { app, folder, at }))?
        }
        _ => bail!(
            "usage: {} containers on|off|status|check FILE|apply FILE|undo APP [with-copy]|update APP|remove APP [keep-data|everything]|remove-all --sure|place APP FOLDER [PATH]|other APP|network APP on|off",
            super::me()
        ),
    };
    let last = |r: &ContainersReport| r.last.clone().filter(|l| l.id == id);
    let r = wait(&|r| !r.on || (last(r).is_some() && r.doing.is_none()))?;
    match last(&r) {
        Some(l) if l.ok => {
            println!("{}", l.said);
            if let ["remove", app] = words[..] {
                let me = super::me();
                println!("\nNothing was removed. To do it, keeping its data or not:\n  {me} containers remove {app} keep-data\n  {me} containers remove {app} everything");
            }
        }
        Some(l) => bail!("{}", l.said),
        None => bail!("it was switched off"),
    }
    Ok(())
}
