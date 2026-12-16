//! Application configuration: loading, validation, and persistence.
//!
//! Config is stored as TOML in `~/.config/knotra/config.toml`.
//! Workspace definitions live in `~/.config/knotra/workspaces/`.
//! Operation history lives in `~/.local/share/knotra/history/`.

use knotra_ui::{ThemeChoice, i18n::Locale};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DashboardGrouping {
    #[default]
    Attention,
    ProjectGroup,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DashboardSort {
    #[default]
    Recommended,
    NameAscending,
}

/// Application-level configuration.
///
/// RFC-079 D1: `PartialEq` added so the instrument-driven per-field test in
/// this module's own `tests` can compare a loaded config against an
/// expected one directly, without a per-field match arm of its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// UI display locale.
    pub locale: Locale,
    /// RFC-070 D1: replaces `dark_theme: bool`. `load_config` resolves an
    /// older file's `dark_theme` into this field before the normal typed
    /// parse runs — see `load_config`'s own doc comment — so this field
    /// itself never needs to know the old key existed.
    pub theme: ThemeChoice,
    /// Background refresh interval in seconds (0 = manual only). RFC-073
    /// D12: always one of [`REFRESH_AUTO_STEPS`] once loaded, the same
    /// "select, not a typed number" guarantee D11/D12 give `zoom_percent`'s
    /// own [`ZOOM_STEPS`] — `load_config` snaps any other saved value to
    /// the nearest step.
    pub refresh_interval_secs: u32,
    /// Maximum concurrent repository status reads. RFC-073 D12: always one
    /// of [`SIMULTANEOUS_READS_STEPS`] once loaded.
    pub max_concurrent_reads: usize,
    /// Path to the preferred external editor.
    pub external_editor: Option<String>,
    /// Path to the preferred external merge tool.
    pub external_merge_tool: Option<String>,
    /// Maximum number of operation log entries to keep in memory. RFC-073
    /// D12: always one of [`LOG_SIZE_STEPS`] once loaded. Amendment A5 §2:
    /// takes effect at once in both directions, no restart needed — a
    /// *smaller* value truncates the in-memory list immediately
    /// (`app/misc.rs::handle_settings`'s own `MaxLogEntriesChanged` arm);
    /// a *larger* one re-reads the new window from disk as a `Task`, off
    /// the update path, and merges it back in
    /// (`app/background/mod.rs::history_logs_reloaded`).
    pub max_log_entries: usize,
    /// Enable file-system event monitoring (off by default).
    pub fs_watch_enabled: bool,
    /// Debounce interval in seconds before a FS event triggers a refresh.
    /// RFC-073 D12: always one of [`FS_DEBOUNCE_STEPS`] once loaded.
    pub fs_debounce_secs: u32,
    /// Dashboard section grouping.
    pub dashboard_grouping: DashboardGrouping,
    /// Dashboard project ordering.
    pub dashboard_sort: DashboardSort,
    /// Whether the In progress attention section is collapsed.
    pub dashboard_in_progress_collapsed: bool,
    /// Whether the All set attention section is collapsed.
    pub dashboard_all_set_collapsed: bool,
    /// Parent of the folder most recently added as a project (Task 102) —
    /// "Browse…" starts there next time, if it still exists.
    pub last_project_parent: Option<PathBuf>,
    /// RFC-071 D11: iced's application `scale_factor` is `zoom_percent /
    /// 100`. Always one of [`ZOOM_STEPS`] once loaded — `load_config` snaps
    /// any other saved value to the nearest step (`nearest_zoom_step`), so
    /// every other reader of this field can treat it as pre-validated.
    pub zoom_percent: u16,
}

/// RFC-071 D11: the only four zoom percentages the app allows, ascending.
/// `Settings`' own "Zoom" select offers exactly these, in this order, and
/// [`zoom_step_up`]/[`zoom_step_down`] step through this same list.
pub const ZOOM_STEPS: [u16; 4] = [100, 115, 130, 150];

/// RFC-071 D11: snaps `value` to the nearest of [`ZOOM_STEPS`] — ties
/// favour the lower step (the direction closer to 100%, the least visually
/// disruptive way to round when a saved value cannot be trusted). Used by
/// `load_config` to recover a `config.toml` whose `zoom_percent` holds a
/// value outside the allowed set (an older knotra version did not exist to
/// write one, but a hand-edited file could).
fn nearest_zoom_step(value: u16) -> u16 {
    let mut best = ZOOM_STEPS[0];
    let mut best_diff = (i32::from(best) - i32::from(value)).abs();
    for &step in &ZOOM_STEPS[1..] {
        let diff = (i32::from(step) - i32::from(value)).abs();
        if diff < best_diff {
            best = step;
            best_diff = diff;
        }
    }
    best
}

/// RFC-071 D11: one step up in [`ZOOM_STEPS`], saturating at the top —
/// `Ctrl+Plus`/`Ctrl+=`.
#[must_use]
pub fn zoom_step_up(current: u16) -> u16 {
    let idx = ZOOM_STEPS
        .iter()
        .position(|&s| s == current)
        .expect("zoom_percent is always one of ZOOM_STEPS once loaded");
    ZOOM_STEPS[(idx + 1).min(ZOOM_STEPS.len() - 1)]
}

/// RFC-071 D11: one step down in [`ZOOM_STEPS`], saturating at the bottom —
/// `Ctrl+Minus`.
#[must_use]
pub fn zoom_step_down(current: u16) -> u16 {
    let idx = ZOOM_STEPS
        .iter()
        .position(|&s| s == current)
        .expect("zoom_percent is always one of ZOOM_STEPS once loaded");
    ZOOM_STEPS[idx.saturating_sub(1)]
}

// --- RFC-073 D12: the four number settings, as selects -------------------

/// "Refresh automatically": off, or one of four intervals, in seconds.
pub const REFRESH_AUTO_STEPS: [u32; 5] = [0, 30, 60, 300, 900];

/// "Simultaneous reads" (was "Max concurrent reads").
pub const SIMULTANEOUS_READS_STEPS: [usize; 4] = [2, 4, 8, 16];

/// "History size" (was "Max operation log entries", then "Operation log
/// size" — D20, Amendment A3 §1).
pub const LOG_SIZE_STEPS: [usize; 4] = [100, 200, 500, 1000];

/// "Change detection interval" (FS-watch debounce), in seconds.
pub const FS_DEBOUNCE_STEPS: [u32; 3] = [1, 2, 5];

/// Snaps `value` to the nearest of `steps` (ascending) — ties favour the
/// lower step, the same rule [`nearest_zoom_step`] uses. Shared by every
/// `u32`-typed stepped setting D12 adds; `nearest_zoom_step` itself predates
/// this and is left as its own `u16` function rather than folded in, since
/// zoom is RFC-071's, not D12's.
fn nearest_step_u32(steps: &[u32], value: u32) -> u32 {
    let mut best = steps[0];
    let mut best_diff = best.abs_diff(value);
    for &step in &steps[1..] {
        let diff = step.abs_diff(value);
        if diff < best_diff {
            best = step;
            best_diff = diff;
        }
    }
    best
}

/// [`nearest_step_u32`], for the two `usize`-typed stepped settings — a
/// separate function, not a generic one, because `usize` has no portable
/// lossless conversion to a common signed type `u32` could share (its
/// width is platform-defined), and both settings' own `AppConfig` fields
/// are `usize` already, for reasons outside D12's scope to change.
fn nearest_step_usize(steps: &[usize], value: usize) -> usize {
    let mut best = steps[0];
    let mut best_diff = best.abs_diff(value);
    for &step in &steps[1..] {
        let diff = step.abs_diff(value);
        if diff < best_diff {
            best = step;
            best_diff = diff;
        }
    }
    best
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            locale: Locale::En,
            theme: ThemeChoice::default(),
            refresh_interval_secs: 60,
            max_concurrent_reads: 8,
            external_editor: None,
            external_merge_tool: None,
            max_log_entries: 200,
            fs_watch_enabled: false,
            fs_debounce_secs: 2,
            dashboard_grouping: DashboardGrouping::default(),
            dashboard_sort: DashboardSort::default(),
            dashboard_in_progress_collapsed: false,
            dashboard_all_set_collapsed: true,
            last_project_parent: None,
            zoom_percent: 100,
        }
    }
}

/// Paths used by the application.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_file: PathBuf,
    pub workspaces_dir: PathBuf,
    pub history_dir: PathBuf,
}

impl AppPaths {
    /// Resolves OS-standard config/data directories, degrading — never
    /// failing — to the current working directory when either cannot be
    /// determined (Handoff 033 Task B). The fallback used to be silent: a
    /// user whose environment could not resolve `config_dir()` had their
    /// settings written to `./knotra/config.toml` in whatever directory
    /// knotra happened to be launched from, with no indication anything
    /// unusual had happened. It still falls back — knotra's documented
    /// contract is defaults-plus-warning, never a failed start — but now
    /// says so, and where, mirroring [`crate::config::load_config`]'s own
    /// `(value, Option<String>)` shape rather than introducing a second one.
    pub fn resolve() -> (Self, Option<String>) {
        Self::resolve_from(dirs::config_dir(), dirs::data_local_dir())
    }

    /// The pure decision `resolve` makes, with `dirs::config_dir()`/
    /// `dirs::data_local_dir()`'s results passed in rather than read
    /// directly — a private seam so the warning-producing branch is
    /// testable without `dirs::` being injectable itself (Handoff 034 Item
    /// 2: `resolve` alone could exercise only the "both resolve" case on
    /// any real machine, leaving the actual deliverable of Task B —
    /// producing a correct warning — with no coverage at all).
    fn resolve_from(
        config_root: Option<PathBuf>,
        data_root: Option<PathBuf>,
    ) -> (Self, Option<String>) {
        let mut warnings = Vec::new();

        let config_root = config_root.unwrap_or_else(|| {
            let fallback = PathBuf::from(".");
            warnings.push(format!(
                "Could not determine the OS config directory; using \"{}\" \
                 (the current directory) instead. Settings will be written \
                 to a different place depending on where knotra is launched \
                 from.",
                fallback.display()
            ));
            fallback
        });
        let config_base = config_root.join("knotra");

        let data_root = data_root.unwrap_or_else(|| {
            let fallback = PathBuf::from(".");
            warnings.push(format!(
                "Could not determine the OS data directory; using \"{}\" \
                 (the current directory) instead for operation history.",
                fallback.display()
            ));
            fallback
        });
        let data_base = data_root.join("knotra");

        let paths = AppPaths {
            config_file: config_base.join("config.toml"),
            workspaces_dir: config_base.join("workspaces"),
            history_dir: data_base.join("history"),
        };

        // Joined with a bare newline — distinct from `app::init`'s "\n\n"
        // join of *its* two independent startup warnings (path resolution
        // and config parsing). Both are defensible; this is the one this
        // function commits to, pinned by the tests below rather than left
        // to whichever separator happened to be typed (Handoff 034 §2).
        let warning = (!warnings.is_empty()).then(|| warnings.join("\n"));
        (paths, warning)
    }

    #[cfg(test)]
    pub fn under(base: PathBuf) -> Self {
        AppPaths {
            config_file: base.join("config").join("config.toml"),
            workspaces_dir: base.join("config").join("workspaces"),
            history_dir: base.join("data").join("history"),
        }
    }
}

/// RFC-079 D1: what `load_config` found. Built once, at the end of a load —
/// never a formatted string, so [`crate::view::startup_banner`] (RFC-079
/// D3) composes its own catalog sentence from it, in the user's own
/// language, rather than displaying anything assembled here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigRead {
    /// Every key in the file (or no file at all) loaded as written.
    AllRead,
    /// The file parses, but one or more keys held a value of the wrong
    /// kind (or an unrecognized one, like `theme = "neon"`) and fell back
    /// to [`AppConfig::default`]'s own value for that key alone — every
    /// other key still loaded as written (RFC-079 D1). Carries each
    /// fallen-back key's own field name, in the order `AppConfig`'s
    /// fields are declared, never empty.
    PartlyFellBack(Vec<&'static str>),
    /// Nothing could be read at all: the file's syntax does not parse, or
    /// it could not be opened/read (permissions, a blocked directory, …).
    /// Carries the parser's or the OS's own error text, unchanged, for
    /// Show details (RFC-079 D3) — `AppConfig::default()` is used in
    /// full, and, unlike `PartlyFellBack`, `save_config` must not write
    /// over this file until the user acts (RFC-079 D2 b).
    Unreadable(String),
}

/// RFC-079 D1: reads one key out of `table` on its own — present and
/// valid wins; present but the wrong kind (or, for `enum`s, unrecognized)
/// pushes `key` onto `fallbacks` and falls back to `default`; absent is
/// silently `default`, exactly as `#[serde(default)]` already treated a
/// whole missing file before this RFC (an absent key is "no setting
/// saved yet", never a fallback worth naming). `table.remove` rather than
/// `get` so a leftover, unrecognized key never reaches `try_into::
/// <AppConfig>` for any caller that still does a whole-table parse.
fn take_field<T>(
    table: &mut toml::value::Table,
    key: &'static str,
    default: T,
    fallbacks: &mut Vec<&'static str>,
) -> T
where
    T: serde::de::DeserializeOwned,
{
    match table.remove(key) {
        None => default,
        Some(value) => match value.try_into::<T>() {
            Ok(v) => v,
            Err(_) => {
                fallbacks.push(key);
                default
            }
        },
    }
}

/// RFC-070 D1, folded into RFC-079 D1 (one path, not two — `theme` is no
/// longer handled separately from every other key, only with its own
/// extra compatibility step before the shared per-key rule applies):
/// resolves `theme`/`dark_theme` in a raw, already-parsed TOML table.
/// Mutates `table` in place — removes both keys unconditionally (a stray
/// `dark_theme` an older save left behind never reappears once this file
/// is next saved).
///
/// - `theme` present and valid: wins, untouched, not a fallback.
/// - `theme` present but unrecognized: replaced with the default, and
///   reported as a `"theme"` fallback by the caller — every *other* key
///   in the same file still loads normally, since this is exactly D1's
///   per-key rule, only with `dark_theme` as `theme`'s own extra source.
/// - `theme` absent, `dark_theme` present: maps `true`/`false` to
///   `Dark`/`Light` — not a fallback; this is the documented compatibility
///   mapping, not a malformed value.
/// - Neither present: the default, not a fallback (the same "absent key is
///   silently default" rule [`take_field`] gives every other key).
fn resolve_theme_key(table: &mut toml::value::Table) -> (ThemeChoice, bool) {
    let raw_theme = table.remove("theme");
    let raw_dark_theme = table.remove("dark_theme").and_then(|v| v.as_bool());

    match raw_theme {
        Some(value) => match value.try_into::<ThemeChoice>() {
            Ok(choice) => (choice, false),
            Err(_) => (ThemeChoice::default(), true),
        },
        None => (
            match raw_dark_theme {
                Some(true) => ThemeChoice::Dark,
                Some(false) => ThemeChoice::Light,
                None => ThemeChoice::default(),
            },
            false,
        ),
    }
}

/// RFC-079 D1: reads every [`AppConfig`] field out of `table` on its own —
/// an explicit field literal, not a loop over a type-erased list, so the
/// compiler itself forces every new `AppConfig` field to be added here
/// before the crate builds again; the *test* that each field falls back
/// correctly instead enumerates fields by instrument (serializing
/// `AppConfig::default()`), so it needs no edit when a field is added
/// here. Returns the fallen-back field names in declaration order.
fn read_config_table(mut table: toml::value::Table) -> (AppConfig, Vec<&'static str>) {
    let d = AppConfig::default();
    let mut fallbacks: Vec<&'static str> = Vec::new();

    let (theme, theme_fell_back) = resolve_theme_key(&mut table);
    if theme_fell_back {
        fallbacks.push("theme");
    }

    let cfg = AppConfig {
        locale: take_field(&mut table, "locale", d.locale, &mut fallbacks),
        theme,
        refresh_interval_secs: take_field(
            &mut table,
            "refresh_interval_secs",
            d.refresh_interval_secs,
            &mut fallbacks,
        ),
        max_concurrent_reads: take_field(
            &mut table,
            "max_concurrent_reads",
            d.max_concurrent_reads,
            &mut fallbacks,
        ),
        external_editor: take_field(
            &mut table,
            "external_editor",
            d.external_editor.clone(),
            &mut fallbacks,
        ),
        external_merge_tool: take_field(
            &mut table,
            "external_merge_tool",
            d.external_merge_tool.clone(),
            &mut fallbacks,
        ),
        max_log_entries: take_field(
            &mut table,
            "max_log_entries",
            d.max_log_entries,
            &mut fallbacks,
        ),
        fs_watch_enabled: take_field(
            &mut table,
            "fs_watch_enabled",
            d.fs_watch_enabled,
            &mut fallbacks,
        ),
        fs_debounce_secs: take_field(
            &mut table,
            "fs_debounce_secs",
            d.fs_debounce_secs,
            &mut fallbacks,
        ),
        dashboard_grouping: take_field(
            &mut table,
            "dashboard_grouping",
            d.dashboard_grouping,
            &mut fallbacks,
        ),
        dashboard_sort: take_field(
            &mut table,
            "dashboard_sort",
            d.dashboard_sort,
            &mut fallbacks,
        ),
        dashboard_in_progress_collapsed: take_field(
            &mut table,
            "dashboard_in_progress_collapsed",
            d.dashboard_in_progress_collapsed,
            &mut fallbacks,
        ),
        dashboard_all_set_collapsed: take_field(
            &mut table,
            "dashboard_all_set_collapsed",
            d.dashboard_all_set_collapsed,
            &mut fallbacks,
        ),
        last_project_parent: take_field(
            &mut table,
            "last_project_parent",
            d.last_project_parent.clone(),
            &mut fallbacks,
        ),
        zoom_percent: take_field(&mut table, "zoom_percent", d.zoom_percent, &mut fallbacks),
    };
    (cfg, fallbacks)
}

/// Load configuration from disk, falling back to defaults on any error.
///
/// A missing `config.toml` is "no config yet" only once the directory that
/// should contain it is confirmed genuinely absent (or `config_file` has no
/// parent to blame at all) — `NotFound` alone cannot carry that distinction
/// on every platform, for the same reason `persistence::delete_workspace_file`
/// cannot trust it either (Task 081/082): a config directory blocked by a
/// plain file can report the same `NotFound` kind reading `config.toml`
/// would report if the directory had simply never been created. A blocked
/// directory instead takes the "cannot read" path below, message and all.
///
/// RFC-079 D1: the text is parsed into a raw `toml::Table` first, so
/// [`read_config_table`] can convert each key on its own — only a TOML
/// syntax error (the table itself cannot be parsed) or an I/O error
/// (cannot open/read the file at all) produces
/// [`ConfigRead::Unreadable`]; any other field holding the wrong kind of
/// value falls back on its own, named in [`ConfigRead::PartlyFellBack`].
pub fn load_config(paths: &AppPaths) -> (AppConfig, ConfigRead) {
    match std::fs::read_to_string(&paths.config_file) {
        Ok(text) => match text.parse::<toml::value::Table>() {
            Ok(table) => {
                let (mut cfg, fallbacks) = read_config_table(table);
                // RFC-071 D11: an older file has no `zoom_percent`
                // at all, which `#[serde(default)]` already loads
                // as `AppConfig::default()`'s 100 — already one of
                // `ZOOM_STEPS`, so this snap is a no-op for it.
                // Only a saved value outside the allowed set (a
                // hand-edited file) is actually moved.
                cfg.zoom_percent = nearest_zoom_step(cfg.zoom_percent);
                // RFC-073 D12: the same snap, for the four settings
                // that became selects. An older file's own defaults
                // (60/8/200/2) are already steps, so this moves
                // only a value typed before D12 turned the field
                // into a select (0.33 and earlier let anything
                // through) or one from a hand-edited file.
                //
                // Amendment A5 §1: "Off" (0) is its own choice, not
                // the lower end of the interval scale — snapping it
                // against the whole table (`nearest_step_u32`'s
                // plain call) would read a typed `1` as "closer to
                // Off than to 30s" and silently turn automatic
                // refresh off, the opposite of what a value that
                // small asked for. 0 stays 0 exactly; any other
                // value snaps among the non-zero choices only.
                cfg.refresh_interval_secs = if cfg.refresh_interval_secs == 0 {
                    0
                } else {
                    nearest_step_u32(&REFRESH_AUTO_STEPS[1..], cfg.refresh_interval_secs)
                };
                cfg.max_concurrent_reads =
                    nearest_step_usize(&SIMULTANEOUS_READS_STEPS, cfg.max_concurrent_reads);
                cfg.max_log_entries = nearest_step_usize(&LOG_SIZE_STEPS, cfg.max_log_entries);
                cfg.fs_debounce_secs = nearest_step_u32(&FS_DEBOUNCE_STEPS, cfg.fs_debounce_secs);
                let read = if fallbacks.is_empty() {
                    ConfigRead::AllRead
                } else {
                    ConfigRead::PartlyFellBack(fallbacks)
                };
                (cfg, read)
            }
            Err(e) => (AppConfig::default(), ConfigRead::Unreadable(e.to_string())),
        },
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && paths
                    .config_file
                    .parent()
                    .is_none_or(crate::persistence::treat_missing_directory_as_absent) =>
        {
            (AppConfig::default(), ConfigRead::AllRead)
        }
        Err(e) => (AppConfig::default(), ConfigRead::Unreadable(e.to_string())),
    }
}

/// Persist configuration to disk, atomically (Handoff 033 Task A) — this is
/// called on every dashboard Group/Sort change and section collapse, not
/// only an explicit Save, so a bare truncating write is a real exposure
/// rather than a theoretical one.
pub fn save_config(config: &AppConfig, paths: &AppPaths) -> Result<(), String> {
    if let Some(parent) = paths.config_file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create config dir: {e}"))?;
    }
    let text = toml::to_string_pretty(config).map_err(|e| format!("serialization error: {e}"))?;
    crate::atomic_write::write(&paths.config_file, text)
        .map_err(|e| format!("cannot write config.toml: {e}"))
}

/// RFC-079 D2: the first `config.toml.unreadable` name beside
/// `config_file` that nothing currently occupies — `config.toml.unreadable`
/// itself, then `-2`, `-3`, … (D2's "one copy per episode, never one per
/// start": a name already on disk is never overwritten, since it is some
/// earlier episode's own kept copy).
fn next_unreadable_copy_path(config_file: &std::path::Path) -> PathBuf {
    let base = config_file.with_file_name("config.toml.unreadable");
    if !base.exists() {
        return base;
    }
    let mut n: u32 = 2;
    loop {
        let candidate = config_file.with_file_name(format!("config.toml.unreadable-{n}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// RFC-079 D2 a/b: keeps `config_file`'s current bytes, byte for byte, at
/// the next available [`next_unreadable_copy_path`] beside it, and returns
/// that path. `std::fs::copy` rather than a read-then-write round trip —
/// copies the bytes directly, with no serialization step that could itself
/// fail or normalize anything in a file this function must leave exactly as
/// it was.
pub(crate) fn keep_unreadable_copy(config_file: &std::path::Path) -> Result<PathBuf, String> {
    let dest = next_unreadable_copy_path(config_file);
    std::fs::copy(config_file, &dest)
        .map_err(|e| format!("cannot keep a copy of config.toml: {e}"))?;
    Ok(dest)
}

#[cfg(test)]
pub(crate) mod tests;
