//! RFC-062 D3: catches a fixed-height button whose label was not built
//! through [`knotra_ui::widget::centered_button_label`] (D1) — the shape
//! that put every one of the 21 real sites' labels flush against the
//! button's top edge in the first place. iced 0.14's `button` layout
//! (`layout::padded`) places its content at the padding offset, top-left,
//! and never centres it; that only shows once a button's fixed height
//! (`BUTTON_HEIGHT`/`SMALL_BUTTON_HEIGHT`) exceeds its label's own line
//! height.
//!
//! Scans the same two roots `text_size_guard.rs` does —
//! `crates/knotra-app/src/view/` and `crates/knotra-ui/src/widget/` —
//! since both directories build buttons.
//!
//! **Text-scanning, not a real parser** — same tradeoff every guard in this
//! project accepts. One shape assumption worth stating plainly: a fixed
//! `.height(BUTTON_HEIGHT)`/`.height(SMALL_BUTTON_HEIGHT)` call (including
//! `layout::`-qualified spellings) must be the call **directly** chained
//! onto `button(...)`'s own closing paren — `button(content)
//! .height(BUTTON_HEIGHT)`, whitespace and newlines aside — not onto some
//! other call later in the same chain. Every real site in this codebase is
//! written that way; RFC-062's own migration confirmed it site by site
//! rather than assuming it. A `.height(...)` call found on a fixed height
//! that is **not** chained directly off `button(...)` fails loudly, naming
//! the file and line, rather than being silently skipped — that shape
//! would mean either a non-button use of these constants appeared (outside
//! what they exist for) or this guard's own adjacency assumption needs
//! revisiting, and either is worth a human looking rather than a quiet
//! pass.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;
