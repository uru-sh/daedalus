//! Whom an app never opens to, whatever was chosen. Most of it is of one open to
//! whoever brings its key from the internet (`Who::Keyed`).

use super::*;

/// Why an app with this manifest opens to nobody from the internet by a key, on
/// whatever computer it is.
pub fn never_keyed(m: &Value) -> Option<String> {
    let name = m["name"].as_str().unwrap_or("It");
    if !m["services"]["web"].is_object() {
        return Some(format!("{name} has no page to open"));
    }
    if m["services"]["web"].get("signedInAs").is_some() {
        return Some(format!(
            "{name} is told who opens it by the home's sign-in, and a key says nobody. Choose the people you invite"
        ));
    }
    let of_the_home = [rows::SIGN_IN, offers::MODELS, "database"];
    let mut offers = of_the_home.iter().filter_map(|o| m["offers"].get(o));
    offers
        .next()
        .map(|_| format!("{name} serves the whole home, so it never opens to the internet"))
}

impl Resolver<'_> {
    /// Why this one never opens to `who`, if so.
    pub(super) fn not_open_to(&self, who: Who) -> Option<String> {
        let name = self.name();
        let told = self.m["services"]["web"].get("signedInAs").is_some();
        if who == Who::Everyone && told {
            return Some(format!(
                "{name} is told who opens it by the home's sign-in, so it cannot be open to everyone. Choose the people you invite"
            ));
        }
        if who != Who::Keyed {
            return None;
        }
        if !self.here.front {
            return Some(format!(
                "{name} is on {}, where nothing asks for a key. Choose the people you invite",
                self.input.machine
            ));
        }
        never_keyed(self.m)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{alone, answer, moved, opens_to};
    use crate::document::Need;
    use serde_json::json;

    #[test]
    fn an_app_that_is_told_who_opens_it_never_opens_to_everyone() {
        let mut s = alone("badge");
        opens_to(&mut s, "badge", "everyone");
        assert_eq!(
            answer(s).unwrap_err(),
            ["badge: Badge is told who opens it by the home's sign-in, so it cannot be open to everyone. Choose the people you invite"]
        );
    }

    #[test]
    fn only_the_agent_s_front_opens_an_app_to_whoever_has_its_key() {
        let mut s = alone("badge");
        let told = s["modules"]["badge"]["services"]["web"]
            .as_object_mut()
            .and_then(|w| w.remove("signedInAs"));
        opens_to(&mut s, "badge", "keyed");
        assert_eq!(
            answer(s.clone()).unwrap_err(),
            ["badge: Badge is on box, where nothing asks for a key. Choose the people you invite"]
        );
        s["home"]["computers"]["box"]["front"] = json!(true);
        let plan = answer(s.clone()).unwrap();
        let app = &plan.apps["badge"];
        assert!(app.sign_in.is_none());
        let route = app.route.as_ref().unwrap();
        assert_eq!(serde_json::to_value(route).unwrap()["who"], "keyed");
        assert!(!plan.needs().iter().any(|(_, n)| *n == Need::Public));
        // Without a name on the internet there is nothing to open.
        let mut none = s.clone();
        moved(&mut none, "badge", None);
        assert!(answer(none).unwrap_err()[0].contains("has no address on the internet"));
        // Nor one that is told who came: any visitor could say it.
        let mut says = s.clone();
        says["modules"]["badge"]["services"]["web"]["signedInAs"] = told.unwrap();
        assert_eq!(
            answer(says).unwrap_err(),
            ["badge: Badge is told who opens it by the home's sign-in, and a key says nobody. Choose the people you invite"]
        );
        // Never what the whole home stands on.
        for offer in ["sign-in", "models", "database"] {
            let mut s = s.clone();
            s["modules"]["badge"]["offers"][offer] = json!({});
            assert_eq!(
                answer(s).unwrap_err(),
                ["badge: Badge serves the whole home, so it never opens to the internet"],
                "{offer}"
            );
        }
    }
}
