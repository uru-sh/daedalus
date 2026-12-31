//! The places of those who come from the internet (public.rs), counted apart from
//! the home's own.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::atomic::AtomicUsize;
use std::sync::Mutex;

use crate::util::LockExt;

/// Visits at once whose request is not read yet: a moment for each.
pub const KNOCKING: usize = 128;
/// Refused ones that are still sending.
pub const SENDING: usize = 16;
/// Forms on their way: to every name, and of one visitor. A name that is not
/// open takes them too: by a place of its own, or none, it would be known.
pub const FORMS: usize = 64;
pub const FORMS_EACH: usize = 4;
/// Visits that brought a key: in all, and to one app. A browser asks for a
/// hundred things at once here, where at home it asks for six.
pub const GUESTS: usize = 256;
pub const GUESTS_EACH: usize = 128;

#[derive(Default)]
pub struct Places {
    pub knocking: AtomicUsize,
    pub sending: AtomicUsize,
    /// By visitor.
    pub forms: Mutex<BTreeMap<IpAddr, usize>>,
}

/// The place of a form on its way, given back when dropped.
pub struct Form<'a>(&'a Places, IpAddr);
impl<'a> Form<'a> {
    pub fn take(places: &'a Places, from: IpAddr) -> Option<Self> {
        let from = visitor(from);
        let mut all = places.forms.lock_ok();
        let theirs = all.get(&from).copied().unwrap_or_default();
        if theirs >= FORMS_EACH || all.values().sum::<usize>() >= FORMS {
            return None;
        }
        all.insert(from, theirs + 1);
        drop(all);
        Some(Self(places, from))
    }
}
impl Drop for Form<'_> {
    fn drop(&mut self) {
        let mut all = self.0.forms.lock_ok();
        if let Some(n) = all.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                all.remove(&self.1);
            }
        }
    }
}

/// Whose an address is. Of IPv6 a home has up to a /48, told apart by nothing.
fn visitor(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() >> 80 << 80).into(),
        ip => ip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visitor_has_a_few_forms_and_all_of_them_a_number() {
        let places = Places::default();
        let ip = |n: u32| IpAddr::from(n.to_be_bytes());
        let take = |ip| Form::take(&places, ip);
        let one: Vec<_> = (0..FORMS_EACH).map(|_| take(ip(1)).unwrap()).collect();
        assert!(take(ip(1)).is_none());
        let others = 0..(FORMS - FORMS_EACH) as u32;
        let all: Vec<_> = others.map(|n| take(ip(2 + n)).unwrap()).collect();
        assert!(take(ip(1000)).is_none());
        drop(one);
        assert!(take(ip(1)).is_some());
        drop(all);
        assert!(places.forms.lock_ok().is_empty());
        // A home has many networks of IPv6, and one of its visitors all of them.
        let six = |t: &str| t.parse::<IpAddr>().unwrap();
        let _one: Vec<_> = (0..FORMS_EACH)
            .map(|n| take(six(&format!("2001:db8:1:{n:x}00::1"))).unwrap())
            .collect();
        assert!(take(six("2001:db8:1:ffff:ffff::1")).is_none());
        assert!(take(six("2001:db8:2::1")).is_some());
    }
}
