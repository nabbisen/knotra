//! RFC-084: renders one catalogue entry to an exact `NN-<name>.png` file.

use std::path::{Path, PathBuf};

use super::setting::{Setting, physical_size};
use crate::tests::screen_catalogue::entry::Entry;

/// `iced_test::Snapshot::matches_image` is the only public PNG writer
/// this crate's `iced_test` dependency has — it always writes (on an
/// absent target, which this caller guarantees by writing under a
/// private, just-created directory) to `<stem>-{renderer}.png`, never the
/// exact stem given (confirmed by reading `iced_test-0.14.0/src/
/// simulator.rs`'s own `Snapshot::path`, which inserts `-{renderer}`
/// before the extension unconditionally). Write to a throwaway stem, then
/// rename the one file it actually wrote to the real target name.
fn write_exact_png(
    snapshot: iced_test::simulator::Snapshot,
    dir: &Path,
    stem_name: &str,
) -> Result<PathBuf, String> {
    // No extension on this path: `matches_image`'s own `path()` takes
    // whatever `file_stem()` gives (the whole name, unchanged, since
    // there is no extension to strip here), appends `-{renderer}`, then
    // adds `.png` itself — passing an already-`.png`-suffixed name here
    // would instead get its real extension stripped first, corrupting
    // the glob below.
    let stem = dir.join(format!(".tmp-{stem_name}"));
    snapshot
        .matches_image(&stem)
        .map_err(|e| format!("could not write a snapshot under {}: {e}", dir.display()))?;

    let stem_prefix = format!(".tmp-{stem_name}-");
    let written = std::fs::read_dir(dir)
        .map_err(|e| format!("could not read {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&stem_prefix) && n.ends_with(".png"))
        })
        .ok_or_else(|| format!("matches_image did not write a .png under {}", dir.display()))?;

    let dest = dir.join(format!("{stem_name}.png"));
    std::fs::rename(&written, &dest).map_err(|e| {
        format!(
            "could not rename {} to {}: {e}",
            written.display(),
            dest.display()
        )
    })?;

    // Confirm the renamed file is still a real PNG before trusting it —
    // the rename itself cannot corrupt bytes, but this is cheap insurance
    // against a stale/wrong file matching the glob above.
    let file = std::fs::File::open(&dest).map_err(|e| e.to_string())?;
    let decoded = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .map_err(|e| {
            format!(
                "{} is not a readable PNG after renaming: {e}",
                dest.display()
            )
        })?;
    let (w, h) = decoded.info().size();
    if w == 0 || h == 0 {
        return Err(format!("{} decoded with a zero dimension", dest.display()));
    }

    Ok(dest)
}

/// Scrolls the body to its end before rendering, for an [`Entry`] marked
/// [`Entry::scroll_to_end`] — no `AppState` field distinguishes this on
/// its own (iced's own scroll position is runtime), so this simulates a
/// real wheel scroll: point at the body, well clear of the header, then
/// one very large downward delta. `iced`'s own `scrollable` clamps to the
/// content's real extent, so one oversized delta reaches the true end
/// without needing to guess how many lines that is.
fn scroll_to_end<Message, Theme, Renderer>(
    ui: &mut iced_test::Simulator<'_, Message, Theme, Renderer>,
    logical: iced_test::core::Size,
) where
    Theme: iced_test::core::theme::Base,
    Renderer: iced_test::core::Renderer + iced_test::core::renderer::Headless,
{
    ui.point_at(iced_test::core::Point::new(
        logical.width / 2.0,
        logical.height * 0.6,
    ));
    let _ = ui.simulate([iced_test::core::Event::Mouse(
        iced_test::core::mouse::Event::WheelScrolled {
            delta: iced_test::core::mouse::ScrollDelta::Lines {
                x: 0.0,
                y: -10_000.0,
            },
        },
    )]);
}

/// Not every reused `squeeze_guard`/`dialog_footer_guard` scene name is
/// the short, kebab-case shape §1 asks a catalogue entry's own name to be
/// (e.g. `"dashboard selection mode, every reason, failed check"`,
/// `"dialog: remove_project (Remove from list)"`) — worth renaming at the
/// source in a later pass, not attempted here. For a filesystem-safe,
/// readable PNG name regardless: lowercase, every run of anything that
/// isn't `[a-z0-9]` collapsed to one `-`, trimmed of leading/trailing
/// `-`.
pub(super) fn slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut last_was_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_was_dash = false;
        } else if !last_was_dash {
            out.push('-');
            last_was_dash = true;
        }
    }
    out.trim_matches('-').to_owned()
}

pub(super) fn render_entry(
    entry: &Entry,
    setting: &Setting,
    dir: &Path,
    number: usize,
) -> Result<PathBuf, String> {
    // RFC-084 Amendment A1: the state is built under the right locale
    // from the start (`crate::tests::with_test_locale` reaches
    // `make_state`, and through it every fixture that calls it,
    // including the reused `squeeze_guard`/`dialog_footer_guard` ones) --
    // a fixture that bakes a sentence by hand (`state.t(key)` into a
    // field) now takes it from the setting's own catalog, not always
    // English. Setting `state.catalog` again below is a cheap, harmless
    // safety net, not the fix itself.
    let mut state = crate::tests::with_test_locale(setting.locale, || (entry.build)());
    state.catalog = knotra_ui::i18n::Catalog::for_locale(setting.locale);
    // `app_view` reads `state.theme` directly (`view.rs`'s own
    // `state.theme.tokens...` calls) to style every widget — passing the
    // theme only to `Simulator::snapshot` below colours just the outer
    // canvas clear, not a single drawn control. Confirmed live: the first
    // draft of this function left every dialog card white under setting
    // B until this line was added.
    state.theme = (setting.theme)();
    let logical =
        crate::tests::headless::logical_size_at_zoom(physical_size(), setting.zoom_percent);
    crate::tests::headless::resize(&mut state, logical);

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);

    if entry.scroll_to_end {
        scroll_to_end(&mut ui, logical);
    }

    let theme = (setting.theme)();
    let snapshot = ui
        .snapshot(&theme.base)
        .map_err(|e| format!("snapshot failed for {:?}: {e:?}", entry.name))?;

    let stem_name = format!("{number:02}-{}", slug(&entry.name));
    write_exact_png(snapshot, dir, &stem_name)
}
