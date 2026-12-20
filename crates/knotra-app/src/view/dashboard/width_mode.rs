//! RFC-035 R8: the dashboard's width-derived presentation mode.
//!
//! ## History — three mechanisms, in order
//!
//! 1. **Original (RFC-035 Internal Design §Responsive strategy, Stage 4
//!    commit 1):** presentation-derived only, computed inside
//!    `iced::widget::responsive`'s per-layout closure in `dashboard/mod.rs`'s
//!    `view`. Explicitly *not* stored in `AppState`/`AppConfig`, and not
//!    driving a message on resize.
//! 2. **RFC-035's own second step:** `responsive` moved from wrapping just the
//!    dashboard body to wrapping `view.rs`'s whole body composition (screen
//!    content + selection bar + activity strip), computed once and passed
//!    to both `dashboard::view` and `selection_bar::view` — two independent
//!    wrappers would measure different regions and could classify
//!    differently at a band edge, a live risk once a precise-1000px window
//!    was found to measure `999.9983` (see `from_width`'s doc).
//! 3. **RFC-035's own third step, reversing the original decision:** implementing
//!    compact mode's toolbar found that `focus_order` runs
//!    inside `update()`, in direct response to a Tab/Enter `Message` —
//!    which has **no access to `Size` at all**, since `responsive`'s
//!    closure only runs during layout and `iced::window::size()` is an
//!    async `Task`. The moment compact mode changed *which* toolbar targets
//!    exist (not just their layout — Stage 3's row/section mode branching
//!    never needed this), `view` and `focus_order` needed to agree on a
//!    value that `focus_order` had no way to obtain. **`WidthMode` now
//!    lives in `AppState`** (`state.width_mode`), fed by
//!    `Message::WindowResized` (`iced::window::resize_events()` —
//!    iced's own documented subscription shape), seeded at `init` from
//!    `state::INITIAL_WINDOW_SIZE` (no resize event fires before the first
//!    frame). Both `view.rs` and `dashboard::focus_order` now read the same
//!    field. `responsive` is retired from this RFC.
//!
//! The type itself stays defined here rather than moving to `state/`
//! (RFC-035's own placement reasoning still holds despite the mechanism
//! changing again): the dashboard is still the primary consumer and the
//! type's own semantics (R8's breakpoints) are the dashboard's. `pub(crate)`
//! so `state.rs`, `app.rs`, `view.rs`, and `view/selection_bar.rs` can name
//! it.

/// The three width bands RFC-035 R8 defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WidthMode {
    /// 800-999px: two-line rows, collapsed toolbar.
    Compact,
    /// 1000-1279px: bounded three-track rows, full toolbar.
    Standard,
    /// 1280px or more: content left-aligned at a 1200px maximum (RFC-071
    /// D7, revising this band's original "content centred"), tracks do
    /// not grow.
    Wide,
}

impl WidthMode {
    /// R8's breakpoints: `<1000` compact, `1000..1280` standard, `>=1280`
    /// wide.
    ///
    /// `width` is rounded to the nearest pixel first. `responsive`'s
    /// measured `Size` is not exactly the requested window width — an
    /// exactly-1000px window measured `999.9983` in practice (window
    /// chrome/border loss through the layout tree, not a knotra bug), which
    /// landed just on the wrong side of a strict `<1000.0` comparison and
    /// misclassified R8's own first standard-width pixel as compact. Found
    /// empirically with a temporary `eprintln!` probe (since reverted)
    /// while capturing the required evidence, the same
    /// instrument-and-revert discipline used throughout RFC-035's own work.
    pub(crate) fn from_width(width: f32) -> Self {
        let width = width.round();
        if width < 1000.0 {
            WidthMode::Compact
        } else if width < 1280.0 {
            WidthMode::Standard
        } else {
            WidthMode::Wide
        }
    }
}

#[cfg(test)]
mod tests;
