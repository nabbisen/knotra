//! Checkbox primitive, on `snora::design::checkbox` (RFC-075 stage 3) —
//! already one control with its own built-in minimum target
//! (`Tokens::targets.min`, wired to [`super::layout::BUTTON_HEIGHT`] for
//! every theme this crate ships, `theme.rs`) and its own accessible label,
//! drawn as a real part of the target rather than a hover-only tooltip.

use snora::design::Tokens;

use super::layout::Element;

/// A themed checkbox, on `snora::design::checkbox` (RFC-075 stage 3) —
/// already one control with its own
/// built-in minimum target (`Tokens::targets.min`, wired to
/// [`super::layout::BUTTON_HEIGHT`] for every theme this crate ships —
/// `theme.rs`) and its own accessible label, through
/// [`snora_widgets::form::Checkbox::label`]'s own `label` parameter — a
/// real part of the control's target, not a hover-only tooltip, so `label`
/// below is shown, not merely announced.
#[must_use]
pub fn checkbox_control<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    label: impl Into<String>,
    is_checked: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
    id: iced::widget::Id,
) -> Element<'a, Message> {
    snora::design::checkbox(tokens, is_checked, super::layout::APP_DIRECTION)
        .label(label)
        .on_toggle(on_toggle)
        .id(id)
        .into()
}

/// [`checkbox_control`], disabled (no toggle, no focus target) when
/// `on_toggle` is `None` — `snora_widgets::form::Checkbox::on_toggle_maybe`'s
/// own documented behaviour. RFC-089 D6: `changelog.rs`'s per-project
/// picker needs this while generation is running, the same disabled state
/// its old `ghost_control_maybe` gave it.
#[must_use]
pub fn checkbox_control_maybe<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    label: impl Into<String>,
    is_checked: bool,
    on_toggle: Option<impl Fn(bool) -> Message + 'a>,
    id: iced::widget::Id,
) -> Element<'a, Message> {
    snora::design::checkbox(tokens, is_checked, super::layout::APP_DIRECTION)
        .label(label)
        .on_toggle_maybe(on_toggle)
        .id(id)
        .into()
}

/// [`checkbox_control`] without `.label(...)` at all — RFC-075 stage 2 §3:
/// a dashboard row's checkbox draws no label of its own
/// (the project name beside it already says which row it is; a drawn
/// label here would repeat it). The caller supplies today's tooltip text
/// (a hover-only accessible label) by wrapping this element itself —
/// `snora::design::checkbox` has no
/// separate "accessible label, not drawn" parameter of its own, only
/// `.label(...)`, which this skips entirely rather than calling with an
/// empty string.
#[must_use]
pub fn checkbox_control_unlabeled<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    is_checked: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
    id: iced::widget::Id,
) -> Element<'a, Message> {
    snora::design::checkbox(tokens, is_checked, super::layout::APP_DIRECTION)
        .on_toggle(on_toggle)
        .id(id)
        .into()
}

#[cfg(test)]
mod tests;
