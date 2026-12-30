//! An account of the tunnel's own on a Mac, where whoever makes one says its
//! number.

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
