//! Task 139 §4: about.toml's `accepted` and deny.toml's `[licenses].allow`
//! must name the same licences, in the same order -- one list, not two
//! that drift. A licence cargo-deny allows but `cargo about generate`
//! never generates text for (or the reverse) is exactly the gap this
//! closes, and a plain equality check on the two lists, read fresh from
//! disk every run, catches either direction.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;
