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
/// Forms on their way: to names that are open, as many to names that are not,
/// and of one visitor.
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
    /// By whether the name is open, and by visitor.
    pub forms: Mutex<BTreeMap<(bool, IpAddr), usize>>,
}

/// The place of a form on its way, given back when dropped.
pub struct Form<'a>(&'a Places, (bool, IpAddr));
impl<'a> Form<'a> {
    /// A name that is not open has places too, of its own: refused before the
    /// form is read, it would be known by that.
    pub fn take(places: &'a Places, open: bool, from: IpAddr) -> Option<Self> {
        let from = visitor(from);
        let mut all = places.forms.lock_ok();
        let of = |it: &dyn Fn(&(bool, IpAddr)) -> bool| -> usize {
            all.iter().filter(|(k, _)| it(k)).map(|(_, n)| n).sum()
        };
        if of(&|k| k.1 == from) >= FORMS_EACH || of(&|k| k.0 == open) >= FORMS {
            return None;
        }
        *all.entry((open, from)).or_default() += 1;
        drop(all);
        Some(Self(places, (open, from)))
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

/// Whose an address is: of IPv6 a home has 2^64, told apart by nothing.
fn visitor(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).into(),
        ip => ip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visitor_has_a_few_forms_and_a_name_that_is_not_open_its_own() {
        let places = Places::default();
        let ip = |n: u32| IpAddr::from(n.to_be_bytes());
        let take = |open, ip| Form::take(&places, open, ip);
        let one: Vec<_> = (0..FORMS_EACH)
            .map(|_| take(true, ip(1)).unwrap())
            .collect();
        // Nor under another name.
        assert!(take(true, ip(1)).is_none() && take(false, ip(1)).is_none());
        let others = FORMS - FORMS_EACH;
        let all: Vec<_> = (0..others)
            .map(|n| take(true, ip(2 + n as u32)).unwrap())
            .collect();
        assert!(take(true, ip(1000)).is_none());
        let strangers: Vec<_> = (0..FORMS)
            .map(|n| take(false, ip(2000 + n as u32)).unwrap())
            .collect();
        assert!(take(false, ip(1000)).is_none());
        drop(one);
        assert!(take(true, ip(1)).is_some());
        drop((all, strangers));
        assert!(places.forms.lock_ok().is_empty());
        // A home has many addresses of IPv6, and one of its visitors all of them.
        let six = |t: &str| t.parse::<IpAddr>().unwrap();
        let _one: Vec<_> = (0..FORMS_EACH)
            .map(|n| take(true, six(&format!("2001:db8:0:1::{n}"))).unwrap())
            .collect();
        assert!(take(true, six("2001:db8:0:1:ffff::1")).is_none());
        assert!(take(true, six("2001:db8:0:2::1")).is_some());
    }
}
