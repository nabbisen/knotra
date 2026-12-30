//! RFC-084's catalogue: the value type, and the one function that
//! assembles every source of entries into one list.

use crate::state::AppState;

pub(crate) struct Entry {
    pub(super) name: String,
    pub(super) build: Box<dyn Fn() -> AppState>,
    /// §4's drawing step scrolls the body to its end before rendering this
    /// entry — for a state no `AppState` field distinguishes on its own
    /// (iced's own scroll position is runtime, not state). Not read by
    /// this phase's own "ordinary test" (which never renders anything);
    /// kept `pub(crate)` for §4, a later stage of this same handoff, to
    /// read.
    #[allow(dead_code)]
    pub(super) scroll_to_end: bool,
}

impl Entry {
    pub(super) fn new(name: impl Into<String>, build: impl Fn() -> AppState + 'static) -> Self {
        Entry {
            name: name.into(),
            build: Box::new(build),
            scroll_to_end: false,
        }
    }

    pub(super) fn scrolled(
        name: impl Into<String>,
        build: impl Fn() -> AppState + 'static,
    ) -> Self {
        Entry {
            scroll_to_end: true,
            ..Entry::new(name, build)
        }
    }
}

/// `squeeze_guard::scenes()` always appends every `dialog_footer_guard`
/// case a second time, prefixed `"dialog: "` (its own doc comment says so)
/// — skipped here in favour of calling `dialog_footer_guard` directly, by
/// its own names, so each dialog case appears in this catalogue once. Its
/// own 7 shell-bar name-budget stress scenes (prefixed `"shell bar, "`) are
/// measurement fixtures, not catalogue-worthy distinct states, and are
/// skipped the same way.
fn from_squeeze_guard() -> Vec<Entry> {
    crate::tests::squeeze_guard::scenes()
        .into_iter()
        .filter(|scene| {
            !scene.name.starts_with("dialog: ") && !scene.name.starts_with("shell bar, ")
        })
        .map(|scene| Entry {
            name: scene.name,
            build: scene.build,
            scroll_to_end: false,
        })
        .collect()
}

/// RFC-084 Amendment A1 §2: "conflict resolve, many files (Close)" is
/// skipped -- its own project deliberately has neither a `.git` nor a
/// `.jj` marker, for that guard's own purpose (the footer with no
/// project kind detected), which is not a state this catalogue's own
/// `resolve-browsing-many-files-git` entry should show a user meeting
/// instead.
fn from_dialog_footer_guard() -> Vec<Entry> {
    crate::tests::dialog_footer_guard::cases_for_squeeze_check()
        .into_iter()
        .filter(|(name, _build, _ids)| *name != "conflict resolve, many files (Close)")
        .map(|(name, build, _ids)| Entry::new(format!("dialog: {name}"), build))
        .collect()
}

/// A fixed, neutral timestamp for every picture this catalogue's own
/// builders draw a time into — §1's "fixed times" rule. `jiff::Timestamp
/// ::now()` would bake the real date this test happened to run on into a
/// rendered PNG (seen live: "2026-12-30 00:39" on a History row), changing
/// on every run and leaking exactly when the catalogue was last drawn.
pub(super) fn fixed_time() -> jiff::Timestamp {
    "2025-06-02T09:15:00Z"
        .parse()
        .expect("a literal timestamp always parses")
}

/// Every catalogue entry: the two existing guards' own fixtures, plus every
/// entry this handoff's own builders add.
pub(crate) fn entries() -> Vec<Entry> {
    let mut all = from_squeeze_guard();
    all.extend(from_dialog_footer_guard());
    all.extend(super::builders::all());
    all
}
