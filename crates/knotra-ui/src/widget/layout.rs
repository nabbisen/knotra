//! Spacing, typography, and size tokens, plus re-exported `iced` primitives.

// Re-export iced primitives so callers need only one import.
pub use iced::{
    Alignment, Color, Element, Length, Padding,
    widget::{Column, Row, button, column, container, row, scrollable, text, text_input},
};

/// knotra's one, single declared reading direction — left to
/// right. Every snora call that now takes a `LayoutDirection` (`AppLayout
/// ::direction`, `view.rs`; `Notice::new`, `notice.rs`, since 0.64) reads
/// this same constant, so the two can never disagree with each other by a
/// stray literal at one call site and not the other.
pub const APP_DIRECTION: snora::LayoutDirection = snora::LayoutDirection::Ltr;

/// RFC-071 D2 / Amendment A2: the one place knotra ever names a text
/// weight. No view names a `Weight` itself; `text_weight_guard.rs` is the
/// guard that enforces it (the shape of `text_size_guard.rs`, scanning for
/// `Weight::` outside this file).
///
/// **Bold, not Semibold**: asking for weight 600 does not
/// just miss a face, it *changes the family*. On this project's own Linux
/// dev machine, Noto Sans CJK JP ships Regular/Medium/Bold but no SemiBold,
/// while Noto Serif CJK JP does — so a `Weight::Semibold` request on
/// Japanese text resolved to a serif (Mincho) face, silently, while every
/// regular line around it stayed sans (Gothic). Bold (700) exists in the
/// sans family on all three platforms this app ships for: Noto Sans / Noto
/// Sans CJK JP Bold on Linux, Segoe UI / Yu Gothic UI Bold on Windows, the
/// system font / Hiragino Sans W6-W7 on macOS. Weight only ever reinforces
/// another signal (D2: every strong text also differs in role or position
/// from its neighbours) — a system font with no bold face loses only
/// emphasis, never meaning, and iced falls back to the nearest available
/// face on its own; the Semibold case is why "nearest available face" is
/// not by itself a safe assumption, and must be checked by eye, by
/// typeface, not inferred from the request.
pub const STRONG_FONT: iced::Font = iced::Font {
    weight: iced::font::Weight::Bold,
    ..iced::Font::DEFAULT
};

/// Chains onto a `text(...)` the caller already built with its own
/// `.size(...)`/`.line_height(...)` — the same composition
/// `centered_button_label` applies for a button's own label — setting
/// [`STRONG_FONT`]. A `rich_text` span that needs the same weight (RFC-071
/// D4's project name, which also needs a colour that changes with hover/
/// focus — a `Text` widget's `.color()` is static, a `Span`'s is not) calls
/// `.font(STRONG_FONT)` directly rather than through this function, since
/// `strong` is typed to `Text`, not `Span` — the constant is what the guard
/// actually pins, not this wrapper.
#[must_use]
pub fn strong<'a>(
    label: iced::widget::Text<'a, iced::Theme, iced::Renderer>,
) -> iced::widget::Text<'a, iced::Theme, iced::Renderer> {
    label.font(STRONG_FONT)
}

/// RFC-071 D7: the wide band's content-width ceiling, shared by Dashboard,
/// History and Settings so the three screens agree on how far their wide-
/// band content may grow — one constant, not three screens each picking
/// their own number. ~1180-1240px per the Internal Design audit note
/// (RFC-035 R8). Each screen still aligns its own content to the left
/// within this ceiling, rather than centring it (D7 replaces RFC-035 R8's
/// "content centred" with "content left-aligned, at most 1200 px"); a
/// screen whose own content is already narrower than this (Settings'
/// `FORM_MAX_WIDTH`) is simply never constrained by it.
pub const WIDE_CONTENT_WIDTH: f32 = 1200.0;

// --- Accessibility tokens (UX review) ---------------------------------------
// Non-technical users benefit from larger hit targets and more readable body
// text. Primary and secondary actions use BUTTON_HEIGHT; small/inline controls
// inside dense read-only rows may use SMALL_BUTTON_HEIGHT.

/// Minimum height for any primary or secondary action control.
pub const BUTTON_HEIGHT: f32 = 44.0;

/// Reduced height permitted only for inline controls in dense, read-only rows.
pub const SMALL_BUTTON_HEIGHT: f32 = 36.0;

/// RFC-089 Amendment A1 §2: the leading sign column a multi-project row
/// shares with the continuation lines beneath it — the release window's
/// validation/result rows, Get latest's result/waiting rows and their own
/// continuation lines, and Change work area's commands-executed lines.
/// Wide enough that a round `status_badge` at `body_badge_diameter` is
/// never squeezed into an oval (the original D6's `smart_pull.rs`/
/// `context_switch.rs` literal `20.0` was).
pub const SIGN_COLUMN_WIDTH: Length = Length::Fixed(22.0);

/// The gap after [`SIGN_COLUMN_WIDTH`], shared by the same rows — so a
/// continuation line's own content starts exactly where the name and the
/// first line's own content start, never flush against the column.
pub const SIGN_COLUMN_SPACING: f32 = 8.0;

/// RFC-089 Amendment A1 §1: `make_control`'s own horizontal padding,
/// named so a borderless row that still wants its reason under the
/// control's *label* (not its invisible edge), and a hand-rolled control
/// like Change work area's candidate buttons, can share the exact inset
/// `reasoned_control_maybe`'s bordered buttons already use, rather than
/// each guessing at the same `18.0` independently.
pub const CONTROL_HORIZONTAL_PADDING: f32 = 18.0;
