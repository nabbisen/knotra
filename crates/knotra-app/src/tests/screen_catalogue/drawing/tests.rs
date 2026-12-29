//! RFC-084 §4's own two `#[ignore]`d tests — one per setting, so they can run
//! independently, "side by side" (the handoff's own phrase). See
//! [`super`]'s module doc comment for the exact copyable command.

use std::path::{Path, PathBuf};

use super::index::build_index_md;
use super::render::{render_entry, slug};
use super::setting::{Setting, setting_a, setting_b};
use crate::tests::screen_catalogue::entries;

fn screens_dir() -> PathBuf {
    let raw = std::env::var("KNOTRA_SCREENS_DIR").unwrap_or_else(|_| {
        panic!(
            "KNOTRA_SCREENS_DIR is not set -- point it at an absolute, already-existing \
             directory to draw screens into"
        )
    });
    let dir = PathBuf::from(&raw);
    assert!(
        dir.is_absolute(),
        "KNOTRA_SCREENS_DIR ({raw}) must be an absolute path"
    );
    assert!(
        dir.is_dir(),
        "KNOTRA_SCREENS_DIR ({raw}) must already exist as a directory"
    );
    dir
}

/// This test never deletes or overwrites anything — a `a/`/`b/`
/// subfolder already there (from a previous, uncleared run) is refused
/// rather than reused.
fn ensure_fresh_subfolder(parent: &Path, subfolder: &str) -> PathBuf {
    let dir = parent.join(subfolder);
    assert!(
        !dir.exists(),
        "{} already exists -- this test never overwrites or deletes; remove it yourself \
         first if you want a fresh draw",
        dir.display()
    );
    std::fs::create_dir(&dir).unwrap_or_else(|e| panic!("could not create {}: {e}", dir.display()));
    dir
}

/// A stable, deterministic numbering: every catalogue entry, sorted by
/// its own name, 0-indexed — the same order both settings use, so `index.
/// md` (written once, shared by both) stays meaningful for either.
fn numbered_entries() -> Vec<(usize, crate::tests::screen_catalogue::entry::Entry)> {
    let mut entries = entries();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries.into_iter().enumerate().collect()
}

/// Written once; whichever setting's own test runs first wins. Safe
/// either way, since the content depends only on the catalogue and
/// coverage data, not on which setting drew it.
fn write_index_once(parent: &Path, rows: &[(usize, String, String)]) {
    let path = parent.join("index.md");
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut f) => {
            use std::io::Write;
            f.write_all(build_index_md(rows).as_bytes())
                .unwrap_or_else(|e| panic!("could not write {}: {e}", path.display()));
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            // The sibling setting's own test already wrote it.
        }
        Err(e) => panic!("could not write {}: {e}", path.display()),
    }
}

fn draw_setting(setting: &Setting) {
    let parent = screens_dir();
    let dir = ensure_fresh_subfolder(&parent, setting.subfolder);
    let numbered = numbered_entries();

    let rows: Vec<(usize, String, String)> = numbered
        .iter()
        .map(|(number, entry)| {
            (
                *number,
                entry.name.clone(),
                format!("{number:02}-{}.png", slug(&entry.name)),
            )
        })
        .collect();

    for (number, entry) in &numbered {
        render_entry(entry, setting, &dir, *number)
            .unwrap_or_else(|e| panic!("drawing {:?} ({}): {e}", entry.name, setting.subfolder));
    }

    write_index_once(&parent, &rows);
}

#[test]
#[ignore = "draws every catalogue entry to a PNG; needs KNOTRA_SCREENS_DIR, run on demand"]
fn setting_a_is_drawn() {
    draw_setting(&setting_a());
}

#[test]
#[ignore = "draws every catalogue entry to a PNG; needs KNOTRA_SCREENS_DIR, run on demand"]
fn setting_b_is_drawn() {
    draw_setting(&setting_b());
}
