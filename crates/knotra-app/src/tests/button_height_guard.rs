//! RFC-073 D8: every pressable widget built by a `crates/knotra-ui/src/widget/`
//! helper must be at least `SMALL_BUTTON_HEIGHT` tall — a hit area an older
//! user can reliably land on, the whole point of this stage. This guard
//! checks the one thing a visual capture cannot prove by omission: that
//! every bare `button(...)` built **inside knotra-ui's own helper
//! functions** names an explicit height (`BUTTON_HEIGHT`/
//! `SMALL_BUTTON_HEIGHT`, bare or `Length::Fixed(...)`-wrapped — both
//! spellings `button_label_guard.rs` already recognises) somewhere in its
//! own builder chain, rather than falling back to iced's own
//! content-sized default.
//!
//! **RFC-075 handoff stage 1 §2: extended to `control(...)`, the same
//! check for `snora::design::control`-based widgets (`buttons.rs`'s
//! `_control` family, `chip::filter_control`) — `Control`'s own builder is
//! `button`'s (`Control::height` takes the same `impl Into<Length>`), so
//! the identical scan, parametrised over which callee name it looks for,
//! covers both without a second copy of the walking logic.** Seen failing
//! first: a scratch call `control(tokens, text("x")).on_press(Msg::X)`
//! (no height) inserted into `buttons.rs`, reported by name and line, then
//! removed.
//!
//! **Amendment A1 §4 (Review 299 F4): also scans `crates/knotra-app/src/
//! view/`, for `control(` only** — the ad-hoc `control(...)` call sites
//! RFC-075 stage 2 put directly in view code (`shell.rs`'s `nav_control`,
//! `toolbar.rs`'s `arrange_button`, `section.rs`'s tier toggle, and
//! others: the primitive this stage's own page actually builds on). The
//! dev team found this gap themselves — by removing `nav_control`'s own
//! height and watching every existing gate stay green — and reported it
//! rather than silently leaving it; this closes it with the same
//! `check_source` this file already has.
//!
//! **Not `button(` in `view/`**: every pre-existing `button(...)` found
//! there belongs to a window dialog still on knotra's own pre-RFC-075
//! focus model (`overlays/`, `command_palette.rs`, `add_project_modal.rs`,
//! and the rest — stage 5's own territory, out of scope here), built by a
//! different, already-reviewed design `button_style_guard.rs` already
//! covers for choosing *a* style; D8's own height floor was never asked
//! of them, and this amendment does not retroactively ask it now. The
//! test's own doc comment says more.
//!
//! Previously: only `crates/knotra-ui/src/widget/` — the helpers
//! themselves, not every ad-hoc call site in `crates/knotra-app/src/view/`
//! (Amendment A2's `button_style_guard.rs` already enumerates those by
//! hand per D8's own "bring each to the rule or report why not"); this
//! guard was the narrower "per helper" guarantee D8 separately asks for.
//!
//! **Text-scanning, not a real parser**, the same tradeoff every guard in
//! this project accepts.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;
