//! RFC-084 §4: an `#[ignore]`d test per setting that draws every catalogue entry
//! to a PNG through the shared headless harness (`crate::tests::
//! headless`) — no disk, no Git, no environment read into a picture; only
//! the app's own `AppState` and view code, at a window size and locale/
//! zoom/theme [`setting`] picks.
//!
//! Needs `KNOTRA_SCREENS_DIR` set to an absolute, already-existing
//! directory; each setting's own test refuses to overwrite an existing
//! `a/`/`b/` subfolder there (never deletes anything). Writes
//! `a/NN-<name>.png` (setting A) and `b/NN-<name>.png` (setting B), `NN` a
//! stable index from sorting every entry's own name, and one `index.md`
//! naming every entry's number, name, and which type/variant(s)
//! [`super::coverage`] says it shows (either setting's own test writes
//! it; whichever runs first wins, since the content is the same).
//!
//! Run both settings (cold, with the fonts this machine already has —
//! warm, under a minute):
//! ```sh
//! mkdir -p /tmp/knotra-rfc084-screens
//! KNOTRA_SCREENS_DIR=/tmp/knotra-rfc084-screens cargo +1.95 test -p knotra -- --ignored screen_catalogue::drawing
//! ```

mod index;
mod render;
mod setting;
mod tests;
