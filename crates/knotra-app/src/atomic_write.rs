//! Atomic file writes: write-to-temp, `sync_all`, rename-over (Handoff 033
//! Task A).
//!
//! `std::fs::write` truncates the target before writing, so a crash, power
//! loss, or full disk mid-write leaves a truncated file. `config.rs`'s
//! `save_config` is called on every dashboard Group/Sort change and section
//! collapse, not only an explicit Save — a routine one-click action, not a
//! rare one — so the exposure is real rather than theoretical (`033` §1).
//!
//! Depends on nothing but `std`, so both `config.rs` and `persistence.rs`
//! (which already imports `crate::config::AppPaths`) can import this without
//! creating a module cycle.
//!
//! **No directory fsync after the rename.** `rename` itself is atomic on
//! both Unix and Windows (`std::fs::rename` uses `MOVEFILE_REPLACE_EXISTING`
//! on Windows, so an existing destination is replaced there too). The window
//! a directory fsync would additionally close is not sub-millisecond — on
//! ext4 the relevant interval is the journal commit, whose mount default is
//! `commit=5`, up to roughly five seconds — but it still does not protect
//! against corruption: because contents are `sync_all`'d *before* the
//! rename, a crash at any point already yields either the old file wholly
//! intact or the new file wholly intact, never torn or truncated. A
//! directory fsync would only narrow which of those two already-safe states
//! a crash lands in, for a single-user local desktop config file that
//! already degrades safely to defaults-plus-warning on any corruption
//! (`load_config`'s documented contract) — not worth the added complexity,
//! and unlike syncing the temp file's own contents (portable via
//! `File::sync_all`), syncing a directory's metadata has no equivalent
//! cross-platform API in `std`: `File::open` on a directory to get a
//! syncable handle works on Unix but fails outright on Windows, which would
//! mean `#[cfg(unix)]`-gating a guarantee this module otherwise makes
//! unconditionally. Recorded here as a considered choice, not an oversight
//! (`033` §2.5, corrected by `117` §5/Handoff 034 §3).

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Writes `contents` to `path` atomically. `path`'s parent directory must
/// already exist (callers already call `create_dir_all` before persisting;
/// this module does not duplicate that).
///
/// **`path` is resolved with `fs::canonicalize` before anything is derived
/// from it** (Handoff 034 Item 1): when `path` is a symlink — mainstream for
/// a config file kept in a dotfiles repository — a bare rename onto `path`
/// would replace *the link itself* with a regular file, silently breaking
/// it and leaving the file it pointed at holding stale contents. Resolving
/// first puts the temp file beside the *real* file and renames onto the
/// real file, so the swap happens on the file the link points at and the
/// link itself is never touched.
///
/// **A dangling symlink (Handoff 035) is not treated as "nothing exists" —
/// its target's parent directory decides what happens, and the choice
/// between the two is a governing principle, not a convenience call: an
/// operation must never silently destroy something the user created.**
///
/// - If the target's parent directory **exists**, this is the standard way a
///   managed config gets set up (`ln -s ~/dotfiles/knotra/config.toml
///   ~/.config/knotra/config.toml`, then let the app populate it) — the
///   write goes through to that target, exactly as `std::fs::write` (what
///   this module replaced) already did via `open(O_CREAT)` following the
///   link. The symlink is left untouched; only the file it will point at is
///   created.
/// - If the target's parent directory is **missing**, there is nothing safe
///   to write through to, and self-healing by replacing the link with a
///   regular file would destroy something the user deliberately created,
///   irreversibly, with nothing shown. `write` refuses instead: the link is
///   left exactly as it was, and the returned `io::Error` names both the
///   link and the missing directory, so `save_config`'s
///   `format!("cannot write config.toml: {e}")` reaches the status bar with
///   something the user can act on. `load_config`'s existing
///   defaults-plus-warning contract means nothing is lost in the meantime —
///   only the session's in-memory choice, which the user just made again.
///
/// Symlink resolution here goes **exactly one level** past whatever
/// `canonicalize` alone can already resolve — deliberately bounded, not an
/// oversight. `canonicalize` itself already resolves any chain of *valid*
/// symlinks; the one extra level here only ever applies to a *dangling*
/// link, and if that one-level target turns out to be *another* symlink
/// (a dangling chain) this is treated the same as a missing parent
/// directory — refused, nothing touched — rather than chased further.
///
/// This resolution is not only a symlink accommodation — it also makes the
/// same-filesystem guarantee below *more* robust. A symlink may point across
/// a mount boundary; without resolving first, the temp file would land
/// beside the *link* while the rename target is the link itself, which is
/// fine, but if some future caller's `path` were resolved differently the
/// unresolved form risks a temp file and rename target on different
/// filesystems. Resolving first keeps both on the real file's filesystem by
/// construction.
///
/// **Windows note:** `fs::canonicalize` returns the extended-length
/// `\\?\C:\…` form there. This module never stores that path — callers keep
/// their own `AppPaths` — so the only reachable effect is that form
/// appearing inside an error string surfaced to the status bar on a write
/// failure. Cosmetic; not otherwise handled here (`118` §5).
///
/// A temp file is written in the **same directory** as the resolved path
/// (rename across filesystems is not atomic and fails outright), `sync_all`'d
/// before the rename so the atomic swap can never land on a still-empty or
/// partial file, then renamed over the resolved path. The temp file is
/// removed on every failure path so `.tmp` litter never accumulates. If the
/// resolved path already exists, its permission bits are preserved across
/// the swap — `File::create` applies the process umask to the temp file, and
/// a bare rename-over would otherwise silently reset a mode the user
/// deliberately set.
pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let real_path = resolve_write_target(path)?;

    let dir = real_path.parent().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "path has no parent directory")
    })?;
    let file_name = real_path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?;
    let temp_path = dir.join(format!("{}.tmp", file_name.to_string_lossy()));

    if let Err(e) = write_and_sync(&temp_path, contents.as_ref()) {
        let _ = fs::remove_file(&temp_path);
        return Err(e);
    }

    if let Err(e) = preserve_mode(&real_path, &temp_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(e);
    }

    if let Err(e) = fs::rename(&temp_path, &real_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(e);
    }

    Ok(())
}

/// The path `write` should actually write to — resolved, never the symlink
/// itself (Handoffs 034/035). See `write`'s own doc comment for the full
/// reasoning; this function is the decision, kept separate so it can fail
/// (case (a), a dangling link with no safe target) without `write` having
/// touched any file yet.
fn resolve_write_target(path: &Path) -> io::Result<PathBuf> {
    if let Ok(real) = fs::canonicalize(path) {
        return Ok(real);
    }

    // `canonicalize` failed. Either nothing is at `path` at all (first-ever
    // write), or `path` is a symlink whose chain does not fully resolve.
    let Ok(link_meta) = fs::symlink_metadata(path) else {
        return Ok(path.to_path_buf());
    };
    if !link_meta.file_type().is_symlink() {
        return Ok(path.to_path_buf());
    }

    // Resolve exactly one level (the module doc comment's deliberate bound)
    // rather than chasing an unbounded chain. A relative target is joined
    // against the *link's* parent directory, never the process working
    // directory (Handoff 035 §3.1) — getting this wrong would reintroduce
    // the exact launch-directory-dependent bug Handoff 033 Task B removed.
    let raw_target = fs::read_link(path)?;
    let link_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let resolved_target = if raw_target.is_absolute() {
        raw_target
    } else {
        link_dir.join(raw_target)
    };

    // The one-level target is itself another symlink: a dangling chain.
    // `canonicalize` above already resolves any chain that terminates in a
    // real file; reaching here means it does not, so this is refused rather
    // than chased further (Handoff 035 §3.2).
    if let Ok(target_meta) = fs::symlink_metadata(&resolved_target)
        && target_meta.file_type().is_symlink()
    {
        return Err(io::Error::other(format!(
            "\"{}\" points to another symlink (\"{}\") that does not itself \
             resolve to a real file. This only follows one level of a \
             dangling link chain, to avoid an unbounded chase — nothing \
             was written and the symlink was left untouched. Fix the chain \
             manually before trying again.",
            path.display(),
            resolved_target.display(),
        )));
    }

    let target_parent = resolved_target.parent();
    let target_parent_exists =
        target_parent.is_some_and(|p| fs::metadata(p).is_ok_and(|m| m.is_dir()));

    if target_parent_exists {
        // Case (b): a dangling link whose target directory is ready and
        // waiting — write through, as `std::fs::write` already did.
        return Ok(resolved_target);
    }

    // Case (a): nothing safe to write through to. Refuse rather than
    // self-heal by replacing the link with a regular file — that would
    // destroy something the user deliberately created, irreversibly, with
    // nothing shown (owner direction, `119`).
    Err(io::Error::other(format!(
        "\"{}\" is a symlink pointing to a missing location (\"{}\"); the \
         directory it would need to be created in (\"{}\") does not exist. \
         Nothing was written and the symlink was left untouched.",
        path.display(),
        resolved_target.display(),
        target_parent
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| resolved_target.display().to_string()),
    )))
}

fn write_and_sync(temp_path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = File::create(temp_path)?;
    file.write_all(contents)?;
    file.sync_all()
}

#[cfg(unix)]
fn preserve_mode(existing_path: &Path, temp_path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    match fs::metadata(existing_path) {
        Ok(meta) => fs::set_permissions(
            temp_path,
            fs::Permissions::from_mode(meta.permissions().mode()),
        ),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(not(unix))]
fn preserve_mode(_existing_path: &Path, _temp_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests;
