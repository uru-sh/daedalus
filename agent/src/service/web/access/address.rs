//! The two acts that open a way from the internet: an owner shows an app there,
//! `POST /access/api/address/show` `{app, label, domain, password}`, or makes a
//! new key for it, `address/key` `{app, password}`, which answers with that key.
//!
//! Here and not among the operations, because both ask for a passkey or the
//! password again: a page that was left open, or a session taken from one, opens
//! nothing. Nothing that passes this door is journalled, logged or kept.
use super::*;
use crate::service::web::address::{new_key, show};

pub(super) fn owns(path: &str) -> bool {
    matches!(path, "address/show" | "address/key")
}

impl Gate {
    pub(super) async fn address(
        &self,
        parts: &Parts,
        path: &str,
        body: Incoming,
        people: Arc<People>,
    ) -> Result<Response<Body>> {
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
        let again = self.password_again(&people, &me, field(&form, "password"));
        if let Some(res) = again.await? {
            return Ok(res);
        }
        let user = me.person.username.clone();
        let app = field(&form, "app");
        let shows = path == "address/show";
        let (label, domain) = (field(&form, "label"), field(&form, "domain"));
        let did = tokio::task::spawn_blocking(move || {
            tracing::warn!(app, shows, person = %user, "an address on the internet");
            match shows {
                true => show(app, label, domain).map(|()| json!({ "ok": true })),
                false => new_key(&app).map(|key| json!({ "ok": true, "key": key })),
            }
        });
        Ok(match did.await? {
            Ok(said) => reply(StatusCode::OK, &said),
            Err(why) => fail(StatusCode::CONFLICT, "address", &why),
        })
    }
}
