//! An app of another computer. This computer has one line, to its home, and
//! the home has one to each of its computers (crate::line): a visit is a talk
//! (`talk::VISIT`, `to` the app and `at` its computer) from here to the home
//! and from the home to the computer with the app. What follows the yes is the
//! visitor's request, checked here and once more where the app is.
//!
//! The home also says which apps there are (`talk::APPS`): a line with all of
//! them, and another one whenever that changes.

use std::io::{BufRead, BufReader, Read};
use std::time::Duration;

use daedalus_core::net::line::{About, Asked, No};
use serde::Serialize;

use super::{Elsewhere, Front, Why};
use crate::line::talk;
use crate::net::Sock;
use crate::util::Shutdown;
use daedalus_core::net::home::NodeLine;

/// How long the way to the app may take before a page says that its computer
/// does not answer. A person sees something within a second.
const WAY: Duration = Duration::from_millis(900);
/// The longest list.
const LIST: u64 = 1 << 20;

/// A visit to this app, for the one who knows where it is.
pub fn visit(app: &str, computer: Option<&str>) -> About {
    About {
        to: Some(app.into()),
        at: computer.map(Into::into),
        ..talk::VISIT.into()
    }
}

pub fn one_line(what: &impl Serialize) -> Vec<u8> {
    let mut line = serde_json::to_vec(what).unwrap_or_default();
    line.push(b'\n');
    line
}

/// Why this app does not open, for a page.
pub fn why(app: &Elsewhere, no: No) -> Why {
    match no {
        No::Asleep => Why::Asleep {
            app: app.name.clone(),
            computer: app.computer_name.clone(),
        },
        No::Busy => Why::Full,
        No::Unknown | No::NotHere | No::NotAllowed | No::Other => Why::NoApp(app.id.clone()),
    }
}

/// A connection to the front of the computer with this app.
pub fn open(line: &NodeLine, app: &Elsewhere) -> Result<Sock, Why> {
    let talk = line.any(visit(&app.id, Some(&app.computer)), WAY);
    // A home that hears says so at once, before it asks the computer with the
    // app: whoever hears nothing knows which of the two does not answer.
    talk.map(Sock::Line).map_err(|e| match e.no {
        Some(no) => why(app, no),
        None => Why::NoHome(app.name.clone()),
    })
}

/// A visit to an app here, over the line. The line is the home's: it proved
/// the key this computer trusts.
pub fn heard(front: &Front, asked: Asked) {
    let app = asked.about.to.clone();
    let Some(app) = app.filter(|_| asked.about.at.is_none()) else {
        return asked.no(No::NotHere, "");
    };
    if let Ok(talk) = asked.yes() {
        front.line(Sock::Line(talk), &app);
    }
}

/// Keeps the list of the other computers' apps, until `stop`.
pub fn follow(front: &Front, line: &NodeLine, stop: &Shutdown) {
    while !stop.is_stopped() {
        // Out of its home, a computer knows no app but its own.
        if line.has_home() == Some(false) {
            front.there(vec![]);
        }
        let mut heard = false;
        if let Ok(talk) = line.any(talk::APPS, WAY) {
            let mut from = BufReader::new(talk);
            loop {
                let mut text = Vec::new();
                let read = (&mut from).take(LIST).read_until(b'\n', &mut text);
                if !matches!(read, Ok(1..)) || !text.ends_with(b"\n") {
                    break;
                }
                let Ok(apps) = serde_json::from_slice::<Vec<Elsewhere>>(&text) else {
                    break;
                };
                heard = true;
                front.there(apps);
            }
        }
        // A home that is older knows no such talk.
        stop.wait(Duration::from_secs(if heard { 1 } else { 5 }));
    }
}
