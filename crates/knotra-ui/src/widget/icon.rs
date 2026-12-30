//! Lucide icon wrappers.
//!
//! Exposes a curated, named subset of the Lucide icon set. Call sites use a
//! semantic function name (`icon::chevron_down()`) rather than reaching into
//! `snora::lucide` directly, so the whole icon vocabulary knotra uses is
//! visible in one place and grows deliberately, one named function at a time.
//!
//! Accessible labels are **not** attached here — this crate has no i18n
//! catalog knowledge. Callers supply a localized label from `state.t(...)`
//! alongside these icons, typically as a hover tooltip beside an icon-only
//! control (`view/shell.rs::icon_control_with_tooltip`, for one).

pub use snora::widget::icon::{icon_element, icon_element_sized};

/// Renders `icon` at `size`, in `color` — `icon_element`/`icon_element_sized`
/// return a type-erased `Element` with no colour hook, so anything that
/// needs the glyph in a colour other than the surrounding text (RFC-071's
/// status-badge symbol, the project-name "›" cue in `text_secondary`)
/// reproduces `icon_element_sized`'s own glyph construction here, once,
/// with `.color(...)` added.
///
/// The match draws `Text` and `Lucide`, the only variants knotra builds.
/// `Icon` is `#[non_exhaustive]` (snora 0.67, RFC-142), so the match needs
/// the wildcard arm below, which draws `"?"`: a visible mark, not a blank,
/// and no guessed meaning. What guards it: `icon_variant_guard` fails if
/// knotra's code **spells** a variant this match has no arm for — that is
/// the only way to build `Svg`, which has no `From` impl. What does not:
/// a variant that snora adds together with a `From` impl would arrive
/// through `.into()`, unseen by the guard; reading each snora minor's
/// guide, `Icon`'s `From` impls included, covers that.
pub fn colored_icon_element<'a>(
    icon: &snora::Icon,
    size: f32,
    color: iced::Color,
) -> iced::widget::Text<'a, iced::Theme, iced::Renderer> {
    match icon {
        snora::Icon::Lucide(lucide_const) => {
            let glyph = char::from(*lucide_const).to_string();
            iced::widget::text(glyph)
                .font(iced::Font::with_name("lucide"))
                .size(size)
                .color(color)
        }
        snora::Icon::Text(s) => iced::widget::text(s.clone()).size(size).color(color),
        _ => iced::widget::text("?").size(size).color(color),
    }
}

/// The raw Lucide font bytes. Must be registered once at application startup
/// (`iced::application(...).font(knotra_ui::widget::icon::FONT_BYTES)`) or
/// `Icon::Lucide` glyphs render as tofu / missing-glyph boxes.
pub const FONT_BYTES: &[u8] = snora::lucide::LUCIDE_FONT_BYTES;

/// Disclosure chevron (workspace switcher, expandable sections).
pub fn chevron_down() -> snora::Icon {
    snora::lucide::ChevronDown.into()
}

/// Disclosure chevron, open state (RFC-073 Amendment A1: "Arrange", open).
pub fn chevron_up() -> snora::Icon {
    snora::lucide::ChevronUp.into()
}

/// Disclosure chevron, collapsed state (expandable sections).
pub fn chevron_right() -> snora::Icon {
    snora::lucide::ChevronRight.into()
}

/// Settings destination.
pub fn settings() -> snora::Icon {
    snora::lucide::Settings.into()
}

/// History destination.
pub fn history() -> snora::Icon {
    snora::lucide::History.into()
}

/// Dashboard destination.
pub fn dashboard() -> snora::Icon {
    snora::lucide::LayoutDashboard.into()
}

/// Manual status refresh.
pub fn refresh() -> snora::Icon {
    snora::lucide::RefreshCw.into()
}

/// Command palette. RFC-073 D6: a neutral `Search` glyph, not the
/// macOS-only "⌘" `Command` symbol this replaced.
pub fn command_palette() -> snora::Icon {
    snora::lucide::Search.into()
}

/// Close / dismiss.
pub fn close() -> snora::Icon {
    snora::lucide::X.into()
}

/// Create / add (new workspace, new project).
pub fn add() -> snora::Icon {
    snora::lucide::Plus.into()
}

/// Rename.
pub fn rename() -> snora::Icon {
    snora::lucide::Pencil.into()
}

/// Delete / remove (destructive).
pub fn delete() -> snora::Icon {
    snora::lucide::Trash2.into()
}

/// A project (command palette result kind). RFC-089 D6: replaces a typed
/// "⎇" with a named icon.
pub fn project() -> snora::Icon {
    snora::lucide::FolderGit.into()
}

/// A workspace (command palette result kind). RFC-089 D6: replaces a
/// typed "⊞" with a named icon. RFC-089 Amendment A1 §2: "workspace", not
/// "work area" — the comment named the wrong one of knotra's two
/// different things (P2).
pub fn workspace() -> snora::Icon {
    snora::lucide::Layers.into()
}
