//! Select (dropdown) primitive, on `snora::design::select` (RFC-075
//! stage 3). `options` pairs each value with its own already-localized
//! label — `select_control`'s own doc comment says why this is owned data
//! rather than a borrowed slice.
//!
//! RFC-075 Amendment A2 §2: `snora`'s own open-list card is as wide as its
//! widest item, but every item is only as wide as its own words — a click
//! to the right of a shorter item's own text is on the card, but on no
//! item. The card's own empty area does not hold the pointer, so (worse
//! than doing nothing) **the click reaches whatever sits under the list on
//! the page** (confirmed, measured on `13d5883`: a grid of clicks over
//! Settings' Theme list opened Zoom or triggered Refresh; the same over
//! the welcome screen's Group/Sort list opened or closed "All set"). Fixed
//! once, here, for every caller: [`ClickStaysInList`] wraps the select
//! unchanged except for its own `overlay()` — see its own doc comment for
//! the mechanism and why it actually works, not just why it is tried.

use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Event, Length, Rectangle, Size, Theme, Vector};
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
///
/// RFC-075 Amendment A2 §2: wrapped in [`ClickStaysInList`] before it is
/// returned, so every caller gets the fix with no change of its own.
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

    let content: Element<'a, Message> = snora::design::select(
        tokens,
        labeled_options,
        selected.as_ref(),
        move |option: LabeledOption<T>| on_select(option.value),
        super::layout::APP_DIRECTION,
    )
    .opened(opened)
    .on_open_change(on_open_change)
    .id(id)
    .into();

    ClickStaysInList { content }.into()
}

/// Wraps `content` unchanged in every respect except its own `overlay()`:
/// the `overlay::Element` the inner widget produces (`snora`'s open list,
/// while it is open) is itself wrapped in [`NoLeakOverlay`], which is
/// where the actual fix lives. Stateless (`tag()` reports
/// `tree::Tag::stateless()`): this widget tracks nothing of its own, it
/// only ever forwards.
struct ClickStaysInList<'a, Message> {
    content: Element<'a, Message>,
}

impl<'a, Message> From<ClickStaysInList<'a, Message>> for Element<'a, Message>
where
    Message: 'a,
{
    fn from(value: ClickStaysInList<'a, Message>) -> Self {
        Element::new(value)
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for ClickStaysInList<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Widget::size(self.content.as_widget())
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: layout::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: layout::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(
                &mut tree.children[0],
                layout,
                renderer,
                viewport,
                translation,
            )
            .map(|inner| overlay::Element::new(Box::new(NoLeakOverlay { inner })))
    }
}

/// RFC-075 Amendment A2 §2: the actual fix. Wraps the inner overlay
/// unchanged except for [`mouse_interaction`][iced::advanced::overlay::
/// Overlay::mouse_interaction]: where the inner overlay (`snora`'s own
/// open-list card) answers [`mouse::Interaction::None`] — nothing
/// interactive under the cursor there, the card's own empty area — *and*
/// the cursor is over the overlay's own bounds, this answers
/// [`mouse::Interaction::Idle`] instead of forwarding the `None`.
///
/// This is not a cosmetic difference in which cursor icon is drawn.
/// `iced_runtime::user_interface::UserInterface::update` (confirmed by
/// reading it directly) computes the overlay's own `mouse_interaction`
/// once per update, *before* dispatching any event to the base content
/// underneath: if that interaction is anything other than `None`, the
/// `cursor` it then passes to the base tree's own `update()` call is
/// replaced with `mouse::Cursor::Unavailable` — a cursor with no
/// position, which fails every `cursor.is_over(bounds)` check a base
/// control's own press/hover handling runs. Reporting `None` over the
/// gap (today's behaviour) leaves the real cursor position visible to
/// the base tree, so a click there is handled exactly as if the list
/// were not open at all. Reporting anything else — `Idle` is the
/// correct choice: it does not imply a real affordance (`Pointer`,
/// `Grab`, …) over empty space — closes exactly that gap, for every
/// event, while every real item's own `mouse_interaction` (never
/// `None` where an item truly is) is untouched and keeps working
/// exactly as before.
struct NoLeakOverlay<'a, Message> {
    inner: overlay::Element<'a, Message, Theme, iced::Renderer>,
}

impl<Message> overlay::Overlay<Message, Theme, iced::Renderer> for NoLeakOverlay<'_, Message> {
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> layout::Node {
        self.inner.as_overlay_mut().layout(renderer, bounds)
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.inner
            .as_overlay()
            .draw(renderer, theme, style, layout, cursor);
    }

    fn operate(
        &mut self,
        layout: layout::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.inner
            .as_overlay_mut()
            .operate(layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        self.inner
            .as_overlay_mut()
            .update(event, layout, cursor, renderer, clipboard, shell);
    }

    fn mouse_interaction(
        &self,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let real = self
            .inner
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer);
        if real == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Idle
        } else {
            real
        }
    }

    fn overlay<'b>(
        &'b mut self,
        layout: layout::Layout<'b>,
        renderer: &iced::Renderer,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        self.inner.as_overlay_mut().overlay(layout, renderer)
    }

    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}

#[cfg(test)]
mod tests;
