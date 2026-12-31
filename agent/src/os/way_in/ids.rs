//! Numbers: of the tunnel's own account on a Mac, where whoever makes one says
//! its number; and of the computer, so that a key opens nothing on another one.

/// The numbers Apple leaves to accounts nobody signs in to.
const FROM: std::ops::Range<u32> = 300..400;

/// The first number that no line of `lists` (`_name   213`, as `dscl . -list
/// /Users UniqueID` says them) has.
pub fn free(lists: &[&str]) -> Option<u32> {
    let taken: Vec<u32> = lists
        .iter()
        .flat_map(|l| l.lines())
        .filter_map(|l| l.split_whitespace().last()?.parse().ok())
        .collect();
    FROM.into_iter().find(|n| !taken.contains(n))
}

/// The number of `name` in such a list.
pub fn of(name: &str, list: &str) -> Option<u32> {
    let mut lines = list.lines().map(str::split_whitespace);
    lines.find_map(|mut l| (l.next() == Some(name)).then(|| l.next()?.parse().ok())?)
}

/// Which Mac this is, in what `ioreg -rd1 -c IOPlatformExpertDevice` says.
pub fn mac(ioreg: &str) -> Option<&str> {
    let line = ioreg.lines().find(|l| l.contains("\"IOPlatformUUID\""))?;
    line.rsplit('"').nth(1).filter(|id| id.len() == 36)
}

/// Names a computer without saying its number, and a key without saying it.
pub fn named(what: &str) -> String {
    use sha2::Digest;
    hex::encode(&sha2::Sha256::digest(format!("way-in {what}"))[..16])
}
