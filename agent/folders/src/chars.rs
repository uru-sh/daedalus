//! What each word of a folder may be made of. They become an option of a
//! container, a line of a script, a rule of the proxy or a name on the network,
//! so the letters are here, once. Whoever writes one of them still quotes it
//! (nix/lib/plan/nixos.nix, agent/src/node/containers/render.rs).

/// Only these: small letters, capitals and digits, and what `more` has.
fn only(x: &str, more: &[u8]) -> bool {
    !x.is_empty()
        && x.bytes()
            .all(|b| b.is_ascii_alphanumeric() || more.contains(&b))
}
fn small(x: &str) -> bool {
    !x.bytes().any(|b| b.is_ascii_uppercase())
}
fn letter_first(x: &str) -> bool {
    x.starts_with(|c: char| c.is_ascii_alphabetic())
}
/// Every step of a path is one, and none leads out of it.
fn steps(x: &str) -> bool {
    !x.split('/').any(|p| matches!(p, "" | "." | ".."))
}

/// A name on the network and of a container too, so no `-` at its end.
pub fn id(x: &str) -> bool {
    x.len() <= 40 && letter_first(x) && small(x) && only(x, b"-") && !x.ends_with('-')
}

/// `docker.io/library/redis`, also with a port behind its first word.
pub fn image(x: &str) -> bool {
    let Some((host, rest)) = x.split_once('/') else {
        return false;
    };
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (host, None),
    };
    let word =
        |w: &str| w.starts_with(|c: char| c.is_ascii_alphanumeric()) && small(w) && only(w, b"._-");
    let number = |p: &str| p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok();
    x.len() <= 255
        && host.contains('.')
        && word(host)
        && port.is_none_or(number)
        && rest.split('/').all(word)
}

/// What a registry takes as a tag.
pub fn version(x: &str) -> bool {
    x.len() <= 128 && only(x, b"._-") && !x.starts_with(['.', '-'])
}

/// `somebody/notes`
pub fn repository(x: &str) -> bool {
    x.split_once('/').is_some_and(|(owner, name)| {
        only(owner, b"-_") && only(name, b"._-") && !name.starts_with('.')
    })
}

/// The tag of a version, `v{version}`: once, among plain letters.
pub fn tag(x: &str) -> bool {
    x.split_once("{version}").is_some_and(|(before, after)| {
        let tag = format!("{before}0{after}");
        only(&tag, b"._/@+-") && steps(&tag)
    })
}

/// A place in a container, and not all of it.
pub fn place(x: &str) -> bool {
    let inside = x
        .strip_prefix('/')
        .map(|x| x.strip_suffix('/').unwrap_or(x));
    inside.is_some_and(part)
}
/// A folder in a folder, or a file of one.
pub fn part(x: &str) -> bool {
    only(x, b"._/+-") && steps(x)
}

/// What is asked of an address, with what follows a `?`. Two at its beginning
/// would name another computer.
pub fn path(x: &str) -> bool {
    x.starts_with('/')
        && !x.starts_with("//")
        && only(x, b"._~/?=&%-")
        && !x.split(['/', '?']).any(|p| p == "..")
}

/// One that passes without the sign-in, whole or as a beginning.
pub fn open(x: &str) -> bool {
    x.len() > 1 && path(x) && only(x, b"._/-")
}

pub fn header(x: &str) -> bool {
    letter_first(x) && only(x, b"-")
}

/// One that opens a door: it carries a secret the app checks, and says so. What
/// browsers send by themselves does not, but for `Sec-…`, which is theirs alone.
pub fn key_header(x: &str) -> bool {
    let x = x.to_ascii_lowercase();
    let secret = |word: &str| {
        let ends = ["key", "token", "secret", "authorization"];
        ends.iter().any(|end| word.ends_with(end))
    };
    header(&x) && !x.starts_with("sec-") && x.split('-').any(secret)
}

/// One a home sends with a read of a page, in small letters: never one a proxy or
/// a sign-in sets, which an app that trusts them would take as somebody signed
/// in, nor one the connection itself owns.
pub fn sent_header(x: &str) -> bool {
    const OWNED: &[&str] = &[
        "host",
        "connection",
        "cookie",
        "content-length",
        "content-type",
        "transfer-encoding",
        "te",
        "upgrade",
        "forwarded",
        "x-real-ip",
        "referer",
        "origin",
    ];
    const PROXY: &[&str] = &[
        "remote-",
        "x-remote-",
        "x-forwarded-",
        "x-auth",
        "x-user",
        "x-email",
        "x-webauth",
        "x-authentik",
        "x-pomerium",
        "x-vouch",
        "x-tailscale",
        "proxy-",
        "cf-",
    ];
    x.len() <= 64
        && small(x)
        && only(x, b"-")
        && !OWNED.contains(&x)
        && !PROXY.iter().any(|p| x.starts_with(p))
}

/// Who somebody is, in a header: no words of the proxy's own language.
pub fn person(x: &str) -> bool {
    only(x, b"._@-")
}

pub fn variable(x: &str) -> bool {
    only(x, b"_") && !x.starts_with(|c: char| c.is_ascii_digit())
}

/// An extension of the database, and the name of a value of a page.
pub fn word(x: &str) -> bool {
    letter_first(x) && only(x, b"_-")
}

/// `2026-12-28`
pub fn day(x: &str) -> bool {
    let parts: Vec<&str> = x.split('-').collect();
    let within = |p: &str, long: usize, most: u16| {
        p.len() == long && p.parse().is_ok_and(|n: u16| (1..=most).contains(&n))
    };
    only(x, b"-")
        && matches!(parts[..], [y, m, d] if within(y, 4, 9999) && within(m, 2, 12) && within(d, 2, 31))
}

/// Text with nothing in it that cannot be seen. A line may end only in the
/// text of a file.
pub fn seen(x: &str, lines: bool) -> bool {
    !x.chars()
        .any(|c| c.is_control() && !(lines && matches!(c, '\n' | '\r' | '\t')))
}
