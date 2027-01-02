//! An owner deletes for good what an app that is gone left on a computer:
//! `POST /access/api/left/delete` `{computer, app, folder, name, password}`.
//!
//! Here and not among the operations, as machine.rs: it asks the password or the
//! passkey again, so that a page left open cannot do it. `name` is the app's, as
//! the person typed it. Nothing here is a path: the computer knows its own
//! folders (node/containers/left.rs), and looks at everything once more.
//!
//! It is never kept for later: a computer that is off is not asked.
use super::*;
use crate::controller::homes::FIRST;
use crate::core::shared::Shared;
use crate::ipc::rpc::ErrorCode;
use crate::node::containers::{ContainersReport, LeftAsk};

pub(super) fn owns(path: &str) -> bool {
    path == "left/delete"
}

const AWAY: &str = "That computer is asleep or off. Turn it on and try again.";

/// Who is asked: the computer that keeps the home, or another one.
enum On {
    First(Arc<Shared>),
    Other(Arc<crate::controller::link::Registry>, String),
}

impl On {
    fn report(&self) -> Option<ContainersReport> {
        match self {
            On::First(shared) => shared.containers.get(),
            On::Other(registry, id) => {
                let its = registry.list().into_iter().find(|n| n.id == *id);
                its?.status?.containers
            }
        }
    }

    fn delete(&self, ask: LeftAsk) -> Result<(), String> {
        let (registry, id) = match self {
            On::First(shared) => return shared.containers.delete_left(ask),
            On::Other(registry, id) => (registry, id),
        };
        registry.delete_left(id, &ask).map_err(|e| match e.code {
            ErrorCode::Refused => match e.msg.split_once("refused it: ") {
                Some((_, why)) => why.into(),
                None => e.msg,
            },
            ErrorCode::Asleep | ErrorCode::NotFound => AWAY.into(),
            _ => "The computer did not answer. Look at the list, and try again.".into(),
        })
    }
}

fn no(why: impl AsRef<str>) -> Response<Body> {
    fail(StatusCode::CONFLICT, "stays", why.as_ref())
}

impl Gate {
    pub(super) async fn left(
        &self,
        parts: &Parts,
        post: bool,
        body: Incoming,
        people: Arc<People>,
    ) -> Result<Response<Body>> {
        if !post {
            return Ok(fail(
                StatusCode::METHOD_NOT_ALLOWED,
                "method",
                "POST, please.",
            ));
        }
        let form = match self.form(&parts.headers, body).await {
            Ok(f) => f,
            Err(res) => return Ok(res),
        };
        let Some(me) = self.principal(&parts.headers).await? else {
            return Ok(signed_out());
        };
        if me.person.role != Role::Owner {
            return Ok(refused(&Refusal::Forbidden));
        }
        let computer = field(&form, "computer");
        let on = match computer == FIRST {
            true => super::super::own_home::first().map(On::First),
            false => self.registry().map(|r| On::Other(r, computer)),
        };
        let Some(on) = on else {
            return Ok(no(AWAY));
        };
        let ask = LeftAsk {
            app: field(&form, "app"),
            folder: field(&form, "folder"),
        };
        let typed = field(&form, "name");
        // Said before the password is asked for: none is spent on what cannot be.
        let may = {
            let report = on.report();
            let may = report.as_ref().ok_or(AWAY.to_string());
            may.and_then(|r| r.may_delete(&ask).map(|l| l.name.clone()))
        };
        match may {
            Err(why) => return Ok(no(why)),
            Ok(name) if name != typed.trim() => {
                return Ok(fail(
                    StatusCode::BAD_REQUEST,
                    "name",
                    &format!("Type {name} to delete it."),
                ))
            }
            Ok(_) => {}
        }
        if let Some(res) = self
            .password_again(&people, &me, field(&form, "password"))
            .await?
        {
            return Ok(res);
        }
        let user = me.person.username.clone();
        let did = blocking(move || {
            let (app, folder) = (ask.app.clone(), ask.folder.clone());
            let did = on.delete(ask);
            tracing::warn!(app, folder, person = %user, error = did.as_ref().err(), "what an app left is deleted");
            Ok(did)
        })
        .await?;
        Ok(match did {
            Ok(()) => reply(StatusCode::OK, &json!({ "ok": true })),
            Err(why) => no(why),
        })
    }
}

#[cfg(test)]
mod tests;
