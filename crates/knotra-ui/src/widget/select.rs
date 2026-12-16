//! Select (dropdown) primitive, on `snora::design::select` (RFC-075
//! stage 3). `options` pairs each value with its own already-localized
//! label — `select_control`'s own doc comment says why this is owned data
//! rather than a borrowed slice.

use snora::design::Tokens;

use super::layout::Element;

/// A value paired with its already-localized label — the shape
/// `snora::design::select` builds internally from the `(T, String)` pairs
/// callers pass in, so `T` itself never needs a `Display` impl.
#[derive(Clone, PartialEq)]
struct LabeledOption<T> {
    value: T,
    label: String,
}

impl<T> std::fmt::Display for LabeledOption<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// A themed select menu, built on `snora::design::select`. The open/closed
/// state is the **caller's**, not iced's own internal overlay state —
/// `opened` and `on_open_change` thread it through. `options` pairs each
/// value with its already-localized label, built fresh per render (a
/// per-render label, from `state.t(...)`, has no `'static` source to
/// borrow from, so this is owned data rather than a borrowed slice).
///
/// No separate colour function of its own: `snora::design::select` reads
/// its colours straight from `tokens` internally (`snora_widgets::form::
/// Skin::designed`, confirmed by reading it in the registry — a
/// `pub(crate)` type this crate cannot call into, unlike `Control::style`'s
/// open closure), so there is nothing here for a `pub(crate) field_style`-
/// shaped function to wrap. The handoff report's own contrast-coverage
/// section says how this was checked instead.
#[must_use]
pub fn select_control<'a, T, Message>(
    tokens: &Tokens,
    options: Vec<(T, String)>,
    selected: Option<T>,
    opened: bool,
    on_select: impl Fn(T) -> Message + 'a,
    on_open_change: impl Fn(bool) -> Message + 'a,
    id: iced::widget::Id,
) -> Element<'a, Message>
where
    T: PartialEq + Clone + 'a,
    Message: Clone + 'a,
{
    let labeled_options: Vec<LabeledOption<T>> = options
        .into_iter()
        .map(|(value, label)| LabeledOption { value, label })
        .collect();
    let selected = selected.and_then(|value| {
        labeled_options
            .iter()
            .find(|option| option.value == value)
            .cloned()
    });

    snora::design::select(
        tokens,
        labeled_options,
        selected.as_ref(),
        move |option: LabeledOption<T>| on_select(option.value),
        super::layout::APP_DIRECTION,
    )
    .opened(opened)
    .on_open_change(on_open_change)
    .id(id)
    .into()
}

#[cfg(test)]
mod tests;
