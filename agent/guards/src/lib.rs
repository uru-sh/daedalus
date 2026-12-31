//! What the source of this repository may not do, read as text: one test for
//! each rule (tests/guards.rs), and one list of what still does it
//! (exceptions.json).
//!
//! The list has, for each rule and file, how many. More than that fails, and
//! so does fewer: the entry is then lowered or removed, so the list only gets
//! shorter. `DAEDALUS_GUARDS_LOWER=1 cargo test -p daedalus-guards` lowers it.
//! In CI no rule's total may be above the last push's.

pub mod exceptions;
pub mod folders;
pub mod knowledge;
pub mod read;
pub mod rules;
pub mod temporary;
