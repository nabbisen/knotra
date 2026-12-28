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
/// content to lay out and draw. This widget itself is `Fill x Fill` —
/// the real content decides its own final size inside whatever space the
/// parent gives it.
pub fn measured_responsive<'a>(
    probes: Vec<Probe<'a>>,
    view: impl Fn(Size, &[Size]) -> Element<'a, Message> + 'a,
) -> Element<'a, Message> {
    Element::new(MeasuredResponsive {
        probes,
        view: Box::new(view),
        content: iced::widget::Space::new().into(),
        shrink_height: false,
    })
}

/// RFC-033 Amendment A2 §1: as [`measured_responsive`], except this widget
/// is `Fill` width but `Shrink` height — the real available *width* is
/// measured and handed to probes and `view` exactly the same way, but the
/// widget's own final height is the real content's own natural height,
/// never stretched to fill whatever height the parent gives it. Needed
/// for a measurement inside a row that itself sits inside a taller,
/// already-centred container (`shell.rs`'s own header bar): stretching to
/// `Fill` height there would silently undo the row's own natural-height
/// `align_y(Center)` centring, the exact bug Amendment A1 §4 already
/// fixed once at the container level.
pub fn measured_responsive_width<'a>(
    probes: Vec<Probe<'a>>,
    view: impl Fn(Size, &[Size]) -> Element<'a, Message> + 'a,
) -> Element<'a, Message> {
    Element::new(MeasuredResponsive {
        probes,
        view: Box::new(view),
        content: iced::widget::Space::new().into(),
        shrink_height: true,
    })
}

struct MeasuredResponsive<'a> {
    probes: Vec<Probe<'a>>,
    shrink_height: bool,
    view: ViewFn<'a>,
    content: Element<'a, Message>,
}

impl<'a> iced::advanced::Widget<Message, Theme, iced::Renderer> for MeasuredResponsive<'a> {
    fn size(&self) -> Size<Length> {
        if self.shrink_height {
            Size::new(Length::Fill, Length::Shrink)
        } else {
            Size::new(Length::Fill, Length::Fill)
        }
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
        let limits = if self.shrink_height {
            limits.width(Length::Fill)
        } else {
            limits.width(Length::Fill).height(Length::Fill)
        };
        let available = limits.max();

        // RFC-033 Amendment A2 §1: `measured_responsive_width`'s own
        // probes measure a sibling's or a candidate's *own* natural
        // width, unconstrained — never clamped to `available.width`, the
        // way `measured_responsive`'s height-decision probes deliberately
        // are. A `Length::Fixed` icon button probed at `available.width`
        // when the real window is narrower than the sum of every sibling
        // would itself be clamped down during the *probe*, under-
        // reporting the siblings' own true total width — letting a name
        // candidate through that still overflows the real row once laid
        // out at its own full fixed sizes. `measured_responsive`'s own
        // probes still use `available.width`, unchanged: a height-decision
        // probe's whole point is "how tall at the width the real content
        // will actually get."
        let probe_max_width = if self.shrink_height {
            f32::INFINITY
        } else {
            available.width
        };
        let probe_limits =
            layout::Limits::new(Size::ZERO, Size::new(probe_max_width, f32::INFINITY));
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
        let height_request = if self.shrink_height {
            Length::Shrink
        } else {
            Length::Fill
        };
        let size = limits.resolve(Length::Fill, height_request, node.size());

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
