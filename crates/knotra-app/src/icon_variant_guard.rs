//! RFC-078 D2 (Review 351 P1): `snora::Icon` became `#[non_exhaustive]` in
//! snora 0.67 (RFC-142), so `knotra_ui::widget::icon::colored_icon_element`'s
//! match on it needed a wildcard arm to keep compiling. The compiler can no
//! longer refuse to compile the moment a third variant exists — a variant
//! that match does not know how to draw would just silently fall through to
//! the wildcard's own fallback glyph instead.
//!
//! This guard is the replacement: a plain text scan (the same tradeoff
//! `process_command_guard.rs` and `suppressions_guard.rs` already accept in
//! this project) for any `Icon::<Variant>` construction, anywhere in
//! `crates/`, whose `<Variant>` is not one of the names
//! `colored_icon_element`'s own match body gives a dedicated, non-wildcard
//! arm. The "handled" set is read from that function's own body alone —
//! never from the rest of `icon.rs` — so a variant spelled elsewhere in that
//! file, outside the match, cannot be mistaken for one the match actually
//! draws.
//!
//! What this catches: knotra's own code spelling `Icon::Svg(...)` directly
//! (the only way to build `Svg`, which has no `From` impl). What this does
//! not catch: a variant that arrives through `.into()` from a `From` impl
//! snora adds — it is never spelled as `Icon::<Variant>` at the call site,
//! so no text scan sees it. Reading each snora minor's own migration guide,
//! `Icon`'s `From` impls included, is what covers that case instead.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;
