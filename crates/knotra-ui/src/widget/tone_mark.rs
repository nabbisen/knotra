//! RFC-079 Amendment A2 (G2): the boxed notice's own tone mark, drawn
//! pixel-identical to `snora_widgets::design::notice::Notice`'s own
//! (`snora_interaction::StatusMark`) -- reproduced here rather than
//! called, since knotra depends on `snora`, not `snora-interaction`,
//! directly (RFC-075 A2's own rule), and neither `StatusMark` nor
//! `StatusKind` is re-exported through the `snora` facade (`snora` 0.69.0's
//! own `lib.rs` has no `Status`/`interaction` path at all).
//!
//! The parts table in [`parts`] is copied byte-for-byte from
//! `snora-interaction` 0.69.0's own `mark.rs` (pinned in `Cargo.lock`) --
//! "nothing here is derived, so the drawing cannot change by accident" is
//! that module's own words about its table, and a version bump that moves
//! these numbers must update this copy too. `shape_in` and `draw` are the
//! same reproduction, one `renderer.fill_quad` call per part.

use iced::advanced::layout::{self, Layout, Limits};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::Tree;
use iced::advanced::{Renderer as _, Widget, mouse};
use iced::{Background, Border, Color, Length, Pixels, Rectangle, Size, Theme};

/// The tone marks a [`super::NoticeTone`] can take, mirroring
/// `snora_interaction::StatusKind`'s four shapes that
/// `snora_widgets::design::notice::tone_mark` ever maps a [`Tone`] onto
/// (`Debug` has no caller through `Tone` and is left out).
///
/// [`Tone`]: snora::design::Tone
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MarkShape {
    Info,
    Success,
    Warning,
    Error,
}

/// Which colour a part is painted in.
#[derive(Clone, Copy)]
enum Paint {
    Ink,
    Ground,
}

/// One rounded rectangle of a mark, in a 16 x 16 slot: `(x, y, width,
/// height, radius, paint)`.
type Part = (f32, f32, f32, f32, f32, Paint);

/// The side of the design slot every [`Part`] is expressed in.
const SLOT: f32 = 16.0;

fn parts(shape: MarkShape) -> &'static [Part] {
    use Paint::{Ground, Ink};
    match shape {
        MarkShape::Info => &[
            (0.0, 0.0, 16.0, 16.0, 8.0, Ink),
            (2.0, 2.0, 12.0, 12.0, 6.0, Ground),
            (7.0, 4.0, 2.0, 2.0, 1.0, Ink),
            (7.0, 7.0, 2.0, 5.0, 1.0, Ink),
        ],
        MarkShape::Success => &[
            (0.0, 0.0, 16.0, 16.0, 8.0, Ink),
            (2.0, 2.0, 12.0, 12.0, 6.0, Ground),
            (5.0, 5.0, 6.0, 6.0, 3.0, Ink),
        ],
        MarkShape::Warning => &[
            (0.0, 0.0, 16.0, 16.0, 3.0, Ink),
            (7.0, 3.0, 2.0, 6.0, 1.0, Ground),
            (7.0, 11.0, 2.0, 2.0, 1.0, Ground),
        ],
        MarkShape::Error => &[
            (0.0, 0.0, 16.0, 16.0, 8.0, Ink),
            (3.0, 7.0, 10.0, 2.0, 1.0, Ground),
        ],
    }
}

/// Where the shape is drawn in `bounds`: a square of the node's width,
/// centred on the node's height and on a whole logical pixel -- the same
/// snapping `StatusMark`'s own `shape_in` applies, so a mark beside a
/// taller line still lands on the same pixel grid.
fn shape_in(bounds: Rectangle) -> Rectangle {
    let side = bounds.width;
    Rectangle {
        x: bounds.x.round(),
        y: (bounds.y + (bounds.height - side) / 2.0).round(),
        width: side,
        height: side,
    }
}

/// A fixed-size tone mark: `side` square, in a slot `slot_height` tall
/// (`side` itself when not beside a taller line) -- see [`beside_line`]
/// for how callers compute `slot_height`.
///
/// [`beside_line`]: super::notice
pub(super) struct ToneMark {
    shape: MarkShape,
    side: f32,
    slot_height: f32,
    ink: Color,
    ground: Color,
}

impl ToneMark {
    /// `side` pixels square, in a slot `slot_height` pixels tall (never
    /// shorter than `side` itself).
    pub(super) fn new(
        shape: MarkShape,
        side: f32,
        slot_height: f32,
        ink: Color,
        ground: Color,
    ) -> Self {
        Self {
            shape,
            side,
            slot_height: slot_height.max(side),
            ink,
            ground,
        }
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for ToneMark {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        _limits: &Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(self.side, self.slot_height))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = shape_in(layout.bounds());
        let k = bounds.width / SLOT;
        for &(x, y, w, h, radius, paint) in parts(self.shape) {
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: bounds.x + x * k,
                        y: bounds.y + y * k,
                        width: w * k,
                        height: h * k,
                    },
                    border: Border {
                        radius: (radius * k).into(),
                        ..Border::default()
                    },
                    snap: true,
                    ..Quad::default()
                },
                Background::Color(match paint {
                    Paint::Ink => self.ink,
                    Paint::Ground => self.ground,
                }),
            );
        }
    }
}

impl<'a, Message: 'a> From<ToneMark> for super::Element<'a, Message> {
    fn from(mark: ToneMark) -> Self {
        super::Element::new(mark)
    }
}

/// `LineHeight::default().to_absolute(Pixels(size))`, iced's own 1.3x
/// default -- the same formula `StatusMark::layout`'s own `line_of`
/// closure applies, needed here because `slot_height` is computed by the
/// caller ([`super::notice::boxed_notice`]) rather than by this widget
/// itself (unlike `StatusMark`, this widget is always given an explicit
/// pixel size, never a renderer-default one).
pub(super) fn line_height_pixels(size: f32) -> f32 {
    iced::advanced::text::LineHeight::default()
        .to_absolute(Pixels(size))
        .0
}
