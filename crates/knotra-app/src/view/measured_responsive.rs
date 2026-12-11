//! RFC-033 Amendment A7 §2/§3: a `responsive`-shaped widget that also
//! measures a set of "probe" elements' own natural size, at the real
//! available width and an unbounded height, through the real renderer —
//! before the real content is built — so a caller can decide its own
//! layout strategy from real measured numbers rather than a hand-rolled
//! height estimate that risks drifting from the renderer's own text
//! shaping (line wrapping in particular depends on the exact font and
//! width this widget's own real renderer resolves, not a number this
//! crate could precompute without one — the same reasoning
//! `squeeze_guard.rs` itself measures through a real `Simulator` rather
//! than estimating).
//!
//! Each probe is laid out once, independently (not as a column), against
//! `Limits::new(Size::ZERO, Size::new(available.width, f32::INFINITY))` —
//! the real available width, an unconstrained height — and its own
//! resulting `Node::size()` is what the `view` closure receives, in the
//! same order the probes were given. Probe layouts are throwaway: each
//! gets its own fresh `Tree`, discarded immediately after measuring;
//! nothing further ever reads, draws, or sends an event to them, so no
//! persistent widget state (focus, scroll offset, a `text_input`'s own
//! cursor) is created or needed for a probe. Only the final `Element` the
//! `view` closure returns is diffed into this widget's own real,
//! persistent child tree, exactly once per redraw — the same deferred-
//! build shape `iced_widget::responsive` itself uses (this widget's own
//! `layout` mirrors its structure directly: a single real child, diffed
//! inside `layout` rather than `diff`, since the content cannot be known
//! before the probes are measured).

use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Size, Theme, Vector};

use crate::message::Message;

/// One probe: a throwaway element builder, measured once at layout time
/// (see the module doc) and never kept past that.
pub type Probe<'a> = Box<dyn Fn() -> Element<'a, Message> + 'a>;

/// The real-content builder: the widget's own available size, plus every
/// probe's measured natural size in the same order they were given.
type ViewFn<'a> = Box<dyn Fn(Size, &[Size]) -> Element<'a, Message> + 'a>;

/// See the module doc. `probes` are measured in order, at the widget's
/// own real available width and an unbounded height; `view` receives the
/// available [`Size`] this widget itself was given, and each probe's own
/// measured natural [`Size`] in the same order, and must return the real
/// content to lay out and draw.
pub fn measured_responsive<'a>(
    probes: Vec<Probe<'a>>,
    view: impl Fn(Size, &[Size]) -> Element<'a, Message> + 'a,
) -> Element<'a, Message> {
    Element::new(MeasuredResponsive {
        probes,
        view: Box::new(view),
        content: iced::widget::Space::new().into(),
    })
}

struct MeasuredResponsive<'a> {
    probes: Vec<Probe<'a>>,
    view: ViewFn<'a>,
    content: Element<'a, Message>,
}

impl<'a> iced::advanced::Widget<Message, Theme, iced::Renderer> for MeasuredResponsive<'a> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn diff(&self, _tree: &mut Tree) {
        // Deferred to `layout`, which is the only place the real content
        // is known (see the module doc).
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(Length::Fill).height(Length::Fill);
        let available = limits.max();

        let probe_limits =
            layout::Limits::new(Size::ZERO, Size::new(available.width, f32::INFINITY));
        let probe_sizes: Vec<Size> = self
            .probes
            .iter()
            .map(|probe| {
                let mut element = probe();
                let mut probe_tree = Tree::new(&element);
                element
                    .as_widget_mut()
                    .layout(&mut probe_tree, renderer, &probe_limits)
                    .size()
            })
            .collect();

        self.content = (self.view)(available, &probe_sizes);
        tree.diff_children(std::slice::from_ref(&self.content));

        let node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &limits.loose());
        let size = limits.resolve(Length::Fill, Length::Fill, node.size());

        layout::Node::with_children(size, vec![node])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: layout::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().expect("one real child"),
            renderer,
            operation,
        );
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
            layout.children().next().expect("one real child"),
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
            layout.children().next().expect("one real child"),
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
            layout.children().next().expect("one real child"),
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
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().expect("one real child"),
            renderer,
            viewport,
            translation,
        )
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }
}
