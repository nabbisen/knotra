//! Common widget helpers built on top of `iced` and `snora::design`.
//!
//! These are thin wrappers that enforce consistent spacing, typography, and
//! accessible defaults across all screens without embedding business logic.
//! Split from a single `widget.rs` file in RFC-034: this `mod.rs` re-exports
//! every path the rest of the workspace already imports, so the split itself
//! changes no call site.

mod buttons;
pub(crate) mod checkbox;
pub mod chip;
mod escape_first;
mod field;
mod focus;
pub mod icon;
pub mod keyboard;
pub mod keyed;
mod layout;
mod link;
mod list;
pub mod notice;
pub mod overlay;
mod record;
pub(crate) mod ring;
pub mod select;
pub mod status;
mod tone_mark;

pub use buttons::{
    centered_button_label, centered_button_row, current_or_control, danger_control,
    danger_control_maybe, ghost_control, ghost_control_maybe, primary_control,
    primary_control_maybe, reasoned_control_maybe, reasoned_ghost_row_maybe, secondary_control,
    secondary_control_maybe, style,
};
pub use checkbox::{checkbox_control, checkbox_control_maybe, checkbox_control_unlabeled};
pub use escape_first::escape_first;
pub use field::{
    FieldAnnotations, guided_field_entry, guided_field_focused, styled_text_input, validated_field,
};
pub use focus::focus_input;
pub use keyed::{Scope, focus_by_id_page, focus_by_id_window, tab_anchor};
pub use layout::{
    APP_DIRECTION, Alignment, BUTTON_HEIGHT, CONTROL_HORIZONTAL_PADDING, Color, Column, Element,
    Length, Padding, Row, SIGN_COLUMN_SPACING, SIGN_COLUMN_WIDTH, SMALL_BUTTON_HEIGHT, STRONG_FONT,
    WIDE_CONTENT_WIDTH, button, column, container, row, scrollable, strong, text, text_input,
};
pub use link::name_link;
pub use list::{list, list_keyed};
pub use notice::{BOXED_NOTICE_ID, NoticeAction, NoticeTone, notice};
pub use record::record_row;
/// Focus-ring tokens (RFC-033 D7). Re-exported for the same reason as
/// `Tokens` above — RFC-036 R11 is the first consumer.
pub use snora::design::FocusTokens;
/// Snora Design token bundle. Re-exported so view-layer signatures can name
/// `Tokens` without importing `snora::design` directly (RFC-034 R2).
pub use snora::design::Tokens;
pub use status::{Tone, body_badge_diameter, status_badge, symbol as status_symbol};
