//! Toned status-banner primitive (RFC-032), deferred from Stage 1
//! (`098`) until Stage 5 gave it a real consumer.
//!
//! Checked first, per Handoff 030 §5, whether this could be a thin
//! pass-through over `snora::design::notice::Notice` the way `chip`
//! could not be (`094`: the ring needed a `Style` `snora`'s function did
//! not expose). **It can** — `Notice`'s builder (tone/title/body/action/
//! dismiss) has no focus-ring requirement at all (RFC-032's own doc
//! comment: "Focus rings follow the iced 0.14 limitation... documented,
//! not a regression"), so nothing here needed KnotraTheme-level access
//! the way `chip`/`checkbox`/`select` did. This wrapper exists only so
//! call sites go through `knotra_ui::widget` rather than `snora::design`
//! directly (RFC-034 R2/RFC-035 R19), and so `Tone` is nameable from
//! `knotra-app` without a direct `snora` import.
//!
//! **One real constraint did surface**: `Notice`'s own `.action()` is a
//! single slot, and `.dismiss()` is a fixed `"×"` glyph, not a second
//! labelled action. RFC-032 R7's load-error notice needs *two*
//! independent actions — Retry, and a Show/Hide-details toggle — so this
//! wrapper renders only the tone/title/body/one-action part; the
//! details-disclosure affordance and the conditionally-shown raw text are
//! composed by the caller *around* this `Element`, not through it. That
//! is not a workaround for a missing capability (unlike `chip`'s ring) —
//! a details-reveal toggle was never part of what `Notice` models, and
//! composing a second control beside a primitive's output is the same
//! shape `row.rs`'s row actions and `toolbar.rs`'s disclosures already
//! use throughout this RFC.
//!
//! **A second constraint, found during contrast testing (`109` Finding
//! 2/Handoff 031 §3):** `Notice::render` colors its action-button label
//! with the tone's accent color unconditionally (`match self.tone {
//! Tone::Accent => p.accent, ..., Tone::Neutral => p.border, }`) — correct
//! for the five semantic tones, but `p.border` is a decorative/separator
//! role, not a text role, and measures 3.12:1 (light) / 3.50:1 (dark)
//! against `surface` (RFC-056 Stage 1: re-measured after the snora 0.38
//! bump raised border contrast; was 1.28:1/1.32:1 before), still under
//! WCAG AA
//! (`theme.rs::notice_tone_colors_meet_wcag_aa_against_surface_in_both_themes`).
//! `snora::design::Tone` itself is unchanged — narrowing it, or `Notice`'s
//! own tone-to-color mapping, is out of this wrapper's scope. Instead
//! [`NoticeTone`] is this module's own, narrower public parameter type:
//! the five tones `Notice`'s action label can safely carry, with `Neutral`
//! left out entirely rather than admitted and documented as unsafe. A
//! caller who genuinely needs `Tone::Neutral` styling can still reach
//! `snora::design::notice::Notice` directly; `notice()` just does not
//! offer it.

use iced::{
    Alignment, Border, Length,
    widget::{Space, column, container, row, text},
};
use snora::design::{Tokens, Tone};

use super::icon::{colored_icon_element, warning};
use super::layout::Element;

/// The tones [`notice`] can render — a deliberate subset of
/// `snora::design::Tone`'s six variants. See this module's doc comment for
/// why `Neutral` is excluded rather than accepted and documented as unsafe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeTone {
    Accent,
    Success,
    Warning,
    Danger,
    Info,
}

impl NoticeTone {
    fn to_snora(self) -> Tone {
        match self {
            NoticeTone::Accent => Tone::Accent,
            NoticeTone::Success => Tone::Success,
            NoticeTone::Warning => Tone::Warning,
            NoticeTone::Danger => Tone::Danger,
            NoticeTone::Info => Tone::Info,
        }
    }
}

/// One action button, beside the others (`actions`) or the single one
/// `Notice::action` itself models. `id` is only read on the boxed path
/// ([`notice`]'s own doc comment) — `Notice::action` tracks its own
/// internal id when there is exactly one action and no details.
pub struct NoticeAction<Message> {
    pub label: String,
    pub on_press: Message,
    pub id: iced::widget::Id,
}

/// A toned status banner: optional title, one or more body sentences
/// (each its own line), any number of actions, an optional dismiss, and
/// an optional details block -- all inside the one bordered box.
///
/// **Two render paths.** `snora::design::notice::Notice` itself (see this
/// module's own top doc comment) models at most one action, one body
/// string and nothing after it — exactly conflict.rs's own call shape
/// (one sentence, no actions, no details). When `actions` and `details`
/// are both empty *and* `sentences` has at most one entry, this delegates
/// straight to `Notice::render()`, unchanged: pixel-identical to every
/// caller this function had before RFC-079 Amendment A1 (verified in that
/// amendment's own evidence by pixel comparison).
///
/// **Otherwise** (RFC-079 Amendment A1 F6: the startup banner's Show
/// details/Read again/Use default settings must sit *inside* the banner's
/// own box, not as a row of page controls underneath it) this builds the
/// box itself — accent bar, tone mark, sentences, actions, details —
/// since `Notice::render()`'s own box is a single opaque `Element` with no
/// way to add content inside it after the fact. The border/background
/// formula (`notice_outer_style`/`notice_accent_bar_style` in
/// `snora_widgets::design::notice`) is reproduced here rather than called,
/// because both are `pub(super)` there, not exposed to downstream crates.
/// The tone mark itself is drawn with [`colored_icon_element`] and
/// knotra's own Lucide vocabulary ([`warning`]) rather than
/// `snora_interaction::StatusMark` for the same reason — see [`warning`]'s
/// own doc comment.
#[must_use]
pub fn notice<'a, Message: Clone + 'a>(
    tokens: &'a Tokens,
    tone: NoticeTone,
    title: Option<String>,
    sentences: Vec<String>,
    actions: Vec<NoticeAction<Message>>,
    dismiss: Option<NoticeAction<Message>>,
    details: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    // `sentences.len() <= 1` too: two-or-more sentences must never be
    // joined by any literal separator, not even `"\n"` (RFC-079 Amendment
    // A1 F3 is absolute on this -- "no joiner" -- and `Notice::new` takes
    // only one string), so that case always takes the boxed path below,
    // one `text` line per sentence, even when it has no actions or
    // details of its own (e.g. the startup banner's "partly unread" +
    // "kept a copy" pair, with neither Show details nor Read again).
    if actions.is_empty() && details.is_none() && sentences.len() <= 1 {
        let mut builder = snora::design::notice::Notice::new(
            tokens,
            tone.to_snora(),
            sentences.into_iter().next().unwrap_or_default(),
            super::APP_DIRECTION,
        );
        if let Some(title) = title {
            builder = builder.title(title);
        }
        if let Some(dismiss) = dismiss {
            builder = builder.dismiss(dismiss.on_press);
        }
        return builder.render();
    }

    boxed_notice(tokens, tone, title, sentences, actions, dismiss, details)
}

/// The tone's one accent colour (bar and border), reproducing
/// `snora_widgets::design::notice::notice_accent_color`'s own match —
/// `pub(super)` there, so not reusable directly. `Tone`'s six variants
/// (including `Neutral`, which [`NoticeTone`] itself excludes) are matched
/// exhaustively on purpose, the same as the function it mirrors: a
/// seventh `Tone` fails to compile here until it is given a colour too.
fn tone_accent_color(tokens: &Tokens, tone: Tone) -> iced::Color {
    let p = &tokens.palette;
    snora::design::style::color::to_iced_color(match tone {
        Tone::Accent => p.accent,
        Tone::Success => p.success,
        Tone::Warning => p.warning,
        Tone::Danger => p.danger,
        Tone::Info => p.info,
        Tone::Neutral => p.border,
    })
}

/// The shape-based mark each tone takes (RFC-143), mirroring
/// `snora_widgets::design::notice::tone_mark`'s own exhaustive match, but
/// returning one of knotra's own icons (see [`warning`]) instead of a
/// private `snora_interaction::StatusKind`. Only [`NoticeTone::Warning`]
/// has a real caller today (the startup banner); the others are filled in
/// now rather than left as a silent gap for whenever one gains one.
fn tone_mark_icon(tone: NoticeTone) -> Option<snora::Icon> {
    match tone {
        NoticeTone::Warning => Some(warning()),
        NoticeTone::Accent | NoticeTone::Success | NoticeTone::Danger | NoticeTone::Info => None,
    }
}

fn boxed_notice<'a, Message: Clone + 'a>(
    tokens: &'a Tokens,
    tone: NoticeTone,
    title: Option<String>,
    sentences: Vec<String>,
    actions: Vec<NoticeAction<Message>>,
    dismiss: Option<NoticeAction<Message>>,
    details: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let text_color = snora::design::style::color::to_iced_color(tokens.palette.text_primary);
    let surface = snora::design::style::color::to_iced_color(tokens.palette.surface);
    let accent = tone_accent_color(tokens, tone.to_snora());

    let mut content = column![].spacing(tokens.spacing.xs);
    if let Some(title) = title {
        content = content.push(
            text(title)
                .size(snora::design::style::text::title_size(tokens))
                .color(text_color),
        );
    }
    for sentence in sentences {
        content = content.push(
            text(sentence)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .color(text_color)
                .width(Length::Fill),
        );
    }

    let mut content_row = row![].spacing(tokens.spacing.sm).align_y(Alignment::Start);
    if let Some(icon) = tone_mark_icon(tone) {
        content_row = content_row.push(colored_icon_element(
            &icon,
            tokens.typography.body.size,
            text_color,
        ));
    }
    content_row = content_row.push(container(content).width(Length::Fill));

    let mut banner_col = column![content_row].spacing(tokens.spacing.sm);

    if !actions.is_empty() || dismiss.is_some() {
        // `secondary_control` for the real actions (matches what Read
        // again/Use default settings already looked like outside the
        // box); `ghost_control` for dismiss alone, as subdued as the "×"
        // glyph it replaces.
        let mut actions_row = row![].spacing(tokens.spacing.xs).align_y(Alignment::Center);
        for action in actions {
            actions_row = actions_row.push(super::secondary_control(
                tokens,
                action.label,
                action.on_press,
                action.id,
            ));
        }
        if let Some(dismiss) = dismiss {
            actions_row = actions_row.push(super::ghost_control(
                tokens,
                dismiss.label,
                dismiss.on_press,
                dismiss.id,
            ));
        }
        banner_col = banner_col.push(actions_row);
    }

    if let Some(details) = details {
        banner_col = banner_col.push(details);
    }

    let radius = tokens.radius.md;
    container(
        row![
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(4.0)
                .height(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(iced::Background::Color(accent)),
                    ..Default::default()
                }),
            container(banner_col)
                .padding([tokens.spacing.sm, tokens.spacing.md])
                .width(Length::Fill),
        ]
        .height(Length::Shrink),
    )
    .style(move |_| container::Style {
        background: Some(iced::Background::Color(surface)),
        border: Border {
            color: accent,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    })
    .id(BOXED_NOTICE_ID)
    .into()
}

/// A fixed id on the boxed box itself (RFC-079 Amendment A1 §5), not a
/// per-call parameter -- nothing else gives this box any focus/operation
/// meaning, so a caller measuring it (e.g. "the actions lie wholly inside
/// the banner") can `iced_selector::id(BOXED_NOTICE_ID)` without `notice`
/// having to grow a parameter only tests need. Only the startup banner
/// takes the boxed path today, so it is unique in practice; even if a
/// second boxed notice is ever shown at once, this id carries no
/// behavior (unlike a focus-tracked control's), so a duplicate is
/// harmless to anything but a test that assumes uniqueness.
pub const BOXED_NOTICE_ID: &str = "knotra_ui.notice.box";
