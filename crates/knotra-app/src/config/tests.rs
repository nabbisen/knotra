use super::*;

/// The regression this whole task exists to prevent from becoming
/// silent: on a normal development machine, `dirs::config_dir()` and
/// `dirs::data_local_dir()` both resolve, so `resolve()` must produce no
/// warning at all — the CI/dev environment this test runs in is exactly
/// such a machine.
#[test]
fn resolve_produces_no_warning_on_a_normal_machine() {
    let (_paths, warning) = AppPaths::resolve();
    assert_eq!(warning, None);
}

#[test]
fn resolve_from_both_present_produces_no_warning() {
    let (_paths, warning) =
        AppPaths::resolve_from(Some(PathBuf::from("/cfg")), Some(PathBuf::from("/data")));
    assert_eq!(warning, None);
}

/// The warning-producing branch had no coverage before this test existed.
#[test]
fn resolve_from_missing_config_dir_names_the_config_directory() {
    let (paths, warning) = AppPaths::resolve_from(None, Some(PathBuf::from("/data")));
    let warning = warning.expect("a warning must be produced");
    assert!(
        warning.contains("config directory"),
        "warning must name which directory failed: {warning:?}"
    );
    assert!(!warning.contains("data directory"), "{warning:?}");
    assert_eq!(paths.config_file, PathBuf::from("./knotra/config.toml"));
}

#[test]
fn resolve_from_missing_data_dir_names_the_data_directory() {
    let (paths, warning) = AppPaths::resolve_from(Some(PathBuf::from("/cfg")), None);
    let warning = warning.expect("a warning must be produced");
    assert!(
        warning.contains("data directory"),
        "warning must name which directory failed: {warning:?}"
    );
    assert!(!warning.contains("config directory"), "{warning:?}");
    assert_eq!(paths.history_dir, PathBuf::from("./knotra/history"));
}

/// Pins the join form this function commits to — a bare `"\n"` — since
/// nothing else would catch it changing silently.
#[test]
fn resolve_from_both_missing_joins_both_messages_with_a_newline() {
    let (_paths, warning) = AppPaths::resolve_from(None, None);
    let warning = warning.expect("a warning must be produced");
    let lines: Vec<&str> = warning.split('\n').collect();
    assert_eq!(
        lines.len(),
        2,
        "both messages must be present, joined by a single newline: {warning:?}"
    );
    assert!(lines[0].contains("config directory"), "{warning:?}");
    assert!(lines[1].contains("data directory"), "{warning:?}");
}

// No dedicated `load_config` tests existed before these —
// only `resolve`/`resolve_from` above, plus indirect round-trip coverage
// in `tests.rs`. Both cases below are new, not duplicates of anything
// pre-existing.

/// The first-run case: the config directory was never created at all.
/// `load_config` must still read this as "no config yet" — unchanged
/// behaviour, not a new guarantee.
#[test]
fn load_config_with_no_config_directory_uses_defaults_and_no_warning() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf()); // config dir never created

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead);
    assert_eq!(
        loaded.refresh_interval_secs,
        AppConfig::default().refresh_interval_secs
    );
    assert_eq!(loaded.theme, AppConfig::default().theme);
}

/// Pinned by name — a brand-new installation (no settings
/// file at all) must load `System` (RFC-087 stage 2 D2), not merely "the
/// current default" (already covered, genericly, by the assertion just
/// above).
#[test]
fn load_config_with_no_settings_file_loads_as_system() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf()); // config dir never created

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead);
    assert_eq!(loaded.theme, ThemeChoice::System);
}

/// RFC-087 stage 2 D2: "a file with no theme" is its own case, distinct
/// from no file at all — a real file, with another key already saved,
/// that simply predates `theme`/`dark_theme` ever being written, must
/// still load the current default (`System`), not `Light`.
#[test]
fn load_config_with_other_keys_but_no_theme_key_loads_as_system() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, "refresh_interval_secs = 300\n")
        .expect("config.toml with no theme/dark_theme key");

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead);
    assert_eq!(loaded.theme, ThemeChoice::System);
    assert_eq!(loaded.refresh_interval_secs, 300);
}

/// A config directory blocked by a plain file must not read
/// as "no config yet" — the same ambiguity removed from
/// `delete_workspace_file` and the two loaders in `persistence.rs`.
#[test]
fn load_config_with_a_blocked_config_directory_reports_and_uses_defaults() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let blocked = tmp.path().join("config");
    std::fs::write(&blocked, "not a directory").expect("blocking file");
    let paths = AppPaths {
        config_file: blocked.join("config.toml"),
        workspaces_dir: blocked.join("workspaces"),
        history_dir: tmp.path().join("data").join("history"),
    };

    let (loaded, read) = load_config(&paths);

    assert!(
        matches!(read, ConfigRead::Unreadable(_)),
        "a blocked directory must be reported: {read:?}"
    );
    assert_eq!(
        loaded.refresh_interval_secs,
        AppConfig::default().refresh_interval_secs
    );
    assert_eq!(loaded.theme, AppConfig::default().theme);
}

/// `last_project_parent` is new. A `config.toml` written before
/// it existed has no such key at all — `#[serde(default)]` must still
/// load it cleanly, with the field empty, not as a parse error.
///
/// RFC-070 D1: also this RFC's own `dark_theme = true` → `Dark`
/// compatibility case — the same file this test already wrote before
/// `theme` existed is exactly an "older file" in D1's sense, so this
/// test carries both assertions rather than a second file being written
/// for the same scenario.
#[test]
fn load_config_without_last_project_parent_key_loads_it_as_none() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, "dark_theme = true\n").expect("older config.toml");

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead);
    assert_eq!(loaded.last_project_parent, None);
    assert_eq!(loaded.theme, ThemeChoice::Dark);
}

/// RFC-070 D1: the other half of the `dark_theme` compatibility
/// mapping — `false` maps to `Light`, not merely "not `Dark`" (a
/// distinction worth its own test: a bug that always produced `Light`
/// regardless of `dark_theme`'s value would pass a test that only
/// checked `true`).
#[test]
fn load_config_with_only_dark_theme_false_maps_to_light() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, "dark_theme = false\n").expect("older config.toml");

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead);
    assert_eq!(loaded.theme, ThemeChoice::Light);
}

/// RFC-070 D1: `theme` wins when both keys are present — an older
/// `dark_theme` left behind by an earlier save must not override a
/// `theme` the user has since explicitly chosen (`save_config` itself
/// never writes both, but a hand-edited or partially-migrated file
/// could).
#[test]
fn load_config_prefers_theme_over_a_present_dark_theme() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(
        &paths.config_file,
        "theme = \"high_contrast_light\"\ndark_theme = true\n",
    )
    .expect("mixed-key config.toml");

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead);
    assert_eq!(loaded.theme, ThemeChoice::HighContrastLight);
}

/// RFC-079 D1: an unrecognized `theme` value falls back to the
/// default alone, named in `ConfigRead::PartlyFellBack`, not a hard
/// parse failure that would also discard every other field in the
/// same file. `refresh_interval_secs` here is the proof: a real,
/// non-default value the user chose, which must still load even
/// though `theme` itself did not.
#[test]
fn load_config_with_an_unknown_theme_value_falls_back_naming_theme() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(
        &paths.config_file,
        "theme = \"neon\"\nrefresh_interval_secs = 300\n",
    )
    .expect("config.toml with an unknown theme value");

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::PartlyFellBack(vec!["theme"]));
    assert_eq!(loaded.theme, AppConfig::default().theme);
    // RFC-073 D12: 300 is already one of `REFRESH_AUTO_STEPS` — this
    // line proves the theme fallback does not disturb an unrelated,
    // already-valid field, not anything about the snap itself (see
    // `load_config_snaps_every_stepped_setting_to_its_nearest_choice`
    // for that).
    assert_eq!(loaded.refresh_interval_secs, 300);
}

/// RFC-079 D1: a config whose every field differs from
/// `AppConfig::default()` — the fixed point this module's own
/// instrument-driven test below corrupts one field of at a time. A new
/// `AppConfig` field forces a compile error here (a struct literal
/// names every field), the same way [`read_config_table`] does — the
/// one spot a new field must still touch, since inventing "a different
/// valid value" for an arbitrary type has no instrument to drive it.
pub(crate) fn non_default_config() -> AppConfig {
    AppConfig {
        locale: Locale::Ja,
        theme: ThemeChoice::Dark,
        refresh_interval_secs: 900,
        max_concurrent_reads: 16,
        external_editor: Some("/usr/bin/vim".to_owned()),
        external_merge_tool: Some("/usr/bin/kdiff3".to_owned()),
        max_log_entries: 1000,
        fs_watch_enabled: true,
        fs_debounce_secs: 5,
        dashboard_grouping: DashboardGrouping::ProjectGroup,
        dashboard_sort: DashboardSort::NameAscending,
        dashboard_in_progress_collapsed: true,
        dashboard_all_set_collapsed: false,
        last_project_parent: Some(PathBuf::from("/tmp/some-project-parent")),
        zoom_percent: 150,
    }
}

/// RFC-079 D1, the enumeration test: every key [`non_default_config`]
/// gives a non-default value is read **from the serialized table
/// itself**, not from a list typed into this test — a new `AppConfig`
/// field is corrupted and checked automatically, with no edit here,
/// the moment [`non_default_config`] above gives it its own non-default
/// value (which the struct-literal form forces).
///
/// For each key: a `config.toml` holding [`non_default_config`]'s own
/// values everywhere, except `key` itself, set to an empty TOML array
/// — a kind no `AppConfig` field accepts. Asserts: `key` alone is named
/// in the result; `key`'s own loaded value equals the *default's*
/// value for that key (nothing else); every other key keeps
/// `non_default_config`'s own value, built by patching one key of its
/// own serialized table rather than a per-field match arm, so this
/// comparison, too, needs no edit for a new field.
#[test]
fn every_appconfig_field_falls_back_on_its_own_when_malformed() {
    let defaults = AppConfig::default();
    let full = non_default_config();
    assert_ne!(
        defaults, full,
        "non_default_config must differ from the default in every field"
    );

    let full_table = toml::Value::try_from(&full)
        .expect("non_default_config always serializes")
        .as_table()
        .expect("AppConfig serializes to a table")
        .clone();
    let defaults_table = toml::Value::try_from(&defaults)
        .expect("AppConfig::default always serializes")
        .as_table()
        .expect("AppConfig serializes to a table")
        .clone();
    let keys: Vec<String> = full_table.keys().cloned().collect();
    assert!(
        keys.len() >= 14,
        "found only {} AppConfig keys -- serialization is broken",
        keys.len()
    );

    for key in &keys {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");

        let mut probe_table = full_table.clone();
        probe_table.insert(key.clone(), toml::Value::Array(vec![]));
        let text = toml::to_string_pretty(&probe_table).expect("serialize probe table");
        std::fs::write(&paths.config_file, text).expect("write probe config.toml");

        let (loaded, read) = load_config(&paths);

        match &read {
            ConfigRead::PartlyFellBack(names) => {
                assert_eq!(names, &[key.as_str()], "key={key}: {read:?}");
            }
            other => panic!("key={key}: expected PartlyFellBack, got {other:?}"),
        }

        // A `None`-valued `Option` field (`external_editor` and
        // friends) serializes to no key at all, not to a null — so
        // `defaults_table` simply lacks that key when its own default
        // is `None`. Removing it from `expected_table` reproduces the
        // same absence, rather than `.expect()`-panicking on a key
        // that was never going to be there.
        let mut expected_table = full_table.clone();
        match defaults_table.get(key) {
            Some(default_value) => {
                expected_table.insert(key.clone(), default_value.clone());
            }
            None => {
                expected_table.remove(key);
            }
        }
        let expected: AppConfig = expected_table
            .try_into()
            .expect("expected_table always deserializes");
        assert_eq!(
            loaded, expected,
            "key={key}: only {key} should differ from non_default_config"
        );
    }
}

/// RFC-079 D1/D2 b: a file whose syntax cannot be parsed at all leaves
/// every field at its default — not one key at a time, the whole file
/// — and the result carries the parser's own message, unchanged, for
/// Show details (RFC-079 D3).
#[test]
fn load_config_with_broken_syntax_uses_every_default_and_carries_the_message() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, "theme = [this is not valid toml\n")
        .expect("broken config.toml");

    let (loaded, read) = load_config(&paths);

    match &read {
        ConfigRead::Unreadable(message) => {
            assert!(
                !message.is_empty(),
                "the parser's own message must not be empty"
            );
        }
        other => panic!("expected Unreadable, got {other:?}"),
    }
    assert_eq!(loaded, AppConfig::default());
}

/// RFC-070 D1, widened by RFC-087 D1: every saved form round-trips —
/// `save_config` then `load_config` returns the same `ThemeChoice`, for
/// each of the five, `System` (`"system"`) included.
#[test]
fn every_theme_choice_round_trips_through_save_and_load() {
    for choice in [
        ThemeChoice::Light,
        ThemeChoice::Dark,
        ThemeChoice::HighContrastLight,
        ThemeChoice::HighContrastDark,
        ThemeChoice::System,
    ] {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let config = AppConfig {
            theme: choice,
            ..AppConfig::default()
        };

        save_config(&config, &paths).expect("save_config");
        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "{choice:?}: {read:?}");
        assert_eq!(loaded.theme, choice);
    }
}

/// RFC-070 D1: `save_config` writes `theme` only — an older
/// `dark_theme` key never reappears once a file has been through one
/// save, even though the saved form happens to still parse as valid
/// TOML if it did.
#[test]
fn save_config_writes_theme_only_not_dark_theme() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    // An explicit theme, not `AppConfig::default()` — this
    // test is about which *key* is written, not which value the
    // default happens to be, and must not break again the next time
    // the default theme changes.
    let config = AppConfig {
        theme: ThemeChoice::Dark,
        ..AppConfig::default()
    };

    save_config(&config, &paths).expect("save_config");
    let text = std::fs::read_to_string(&paths.config_file).expect("read saved config.toml");

    assert!(text.contains("theme = \"dark\""), "{text:?}");
    assert!(!text.contains("dark_theme"), "{text:?}");
}

// RFC-071 D11: zoom tests.

#[test]
fn zoom_percent_defaults_to_100() {
    assert_eq!(AppConfig::default().zoom_percent, 100);
}

/// RFC-073 D11: "an older settings file loads as 100" — a file written before
/// this field existed has no `zoom_percent` key at all.
#[test]
fn load_config_without_zoom_percent_key_loads_as_100() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, "theme = \"dark\"\n").expect("older config.toml");

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead);
    assert_eq!(loaded.zoom_percent, 100);
}

/// RFC-073 D11: "an unknown value loads as the nearest allowed one" — 140 sits
/// exactly between 130 and 150 (both 10 away); `nearest_zoom_step`'s own
/// documented tie-break (favour the lower step) resolves it to 130, not
/// 150 — the case a naive `min_by_key` over `Iterator` would get wrong,
/// since `Iterator::min_by_key` returns the *last* minimum on a tie.
#[test]
fn load_config_with_an_unknown_zoom_percent_snaps_to_the_nearest_step() {
    let cases: &[(u16, u16)] = &[
        (0, 100),
        (107, 100),
        (108, 115),
        (140, 130), // exact tie: 130 (favoured) vs 150
        (999, 150),
    ];
    for &(saved, expected) in cases {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
        std::fs::write(&paths.config_file, format!("zoom_percent = {saved}\n"))
            .expect("config.toml with an out-of-range zoom_percent");

        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "zoom_percent={saved}: {read:?}");
        assert_eq!(
            loaded.zoom_percent, expected,
            "zoom_percent={saved} should snap to {expected}"
        );
    }
}

/// RFC-073 D11: every allowed step round-trips through save and load unchanged.
#[test]
fn every_zoom_step_round_trips_through_save_and_load() {
    for &step in &ZOOM_STEPS {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let config = AppConfig {
            zoom_percent: step,
            ..AppConfig::default()
        };

        save_config(&config, &paths).expect("save_config");
        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "{step}: {read:?}");
        assert_eq!(loaded.zoom_percent, step);
    }
}

#[test]
fn zoom_step_up_steps_through_zoom_steps_and_saturates_at_the_top() {
    assert_eq!(zoom_step_up(100), 115);
    assert_eq!(zoom_step_up(115), 130);
    assert_eq!(zoom_step_up(130), 150);
    assert_eq!(zoom_step_up(150), 150);
}

#[test]
fn zoom_step_down_steps_through_zoom_steps_and_saturates_at_the_bottom() {
    assert_eq!(zoom_step_down(150), 130);
    assert_eq!(zoom_step_down(130), 115);
    assert_eq!(zoom_step_down(115), 100);
    assert_eq!(zoom_step_down(100), 100);
}

// RFC-073 D12: the four stepped settings — "a saved value that is not
// a choice loads as the nearest one, ties going downward, the same as
// zoom".

/// The exact-tie case for each of the four, by analogy with zoom's own
/// 140→130 case: a value exactly between two steps snaps to the lower
/// one.
#[test]
fn load_config_snaps_every_stepped_setting_to_its_nearest_choice() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(
        &paths.config_file,
        "refresh_interval_secs = 180\nmax_concurrent_reads = 6\nmax_log_entries = 350\nfs_debounce_secs = 4\n",
    )
    .expect("config.toml with off-grid values");

    let (loaded, read) = load_config(&paths);

    assert_eq!(read, ConfigRead::AllRead, "{read:?}");
    // 180 is exactly between 60 and 300 (both 120 away): lower wins.
    assert_eq!(loaded.refresh_interval_secs, 60);
    // 6 is exactly between 4 and 8 (both 2 away): lower wins.
    assert_eq!(loaded.max_concurrent_reads, 4);
    // 350 is closer to 200 (150 away) than to 500 (150 away): exact
    // tie, lower wins.
    assert_eq!(loaded.max_log_entries, 200);
    // 4 is closer to 5 (1 away) than to 2 (2 away).
    assert_eq!(loaded.fs_debounce_secs, 5);
}

/// RFC-073 Amendment A5 §1: 0 ("Off") stays 0 exactly, and a non-zero value
/// never snaps down to it — only among the non-zero choices. Before
/// this fix, `nearest_step_u32` snapped `1` to `0` (`REFRESH_AUTO_
/// STEPS`'s own first entry), reading a small typed interval as "turn
/// refresh off", the opposite of the saved intent.
#[test]
fn a_non_zero_refresh_interval_never_snaps_to_off() {
    let cases: [(u32, u32); 7] = [
        (0, 0),
        (1, 30),
        (10, 30),
        (15, 30),
        (45, 30), // exactly between 30 and 60: lower wins.
        (46, 60),
        (2000, 900),
    ];
    for (saved, expected) in cases {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
        std::fs::write(
            &paths.config_file,
            format!("refresh_interval_secs = {saved}\n"),
        )
        .expect("write config.toml");

        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "{saved}: {read:?}");
        assert_eq!(
            loaded.refresh_interval_secs, expected,
            "saved {saved} must load as {expected}"
        );
    }
}

#[test]
fn every_refresh_auto_step_round_trips_through_save_and_load() {
    for &step in &REFRESH_AUTO_STEPS {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let config = AppConfig {
            refresh_interval_secs: step,
            ..AppConfig::default()
        };

        save_config(&config, &paths).expect("save_config");
        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "{step}: {read:?}");
        assert_eq!(loaded.refresh_interval_secs, step);
    }
}

#[test]
fn every_simultaneous_reads_step_round_trips_through_save_and_load() {
    for &step in &SIMULTANEOUS_READS_STEPS {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let config = AppConfig {
            max_concurrent_reads: step,
            ..AppConfig::default()
        };

        save_config(&config, &paths).expect("save_config");
        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "{step}: {read:?}");
        assert_eq!(loaded.max_concurrent_reads, step);
    }
}

#[test]
fn every_log_size_step_round_trips_through_save_and_load() {
    for &step in &LOG_SIZE_STEPS {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let config = AppConfig {
            max_log_entries: step,
            ..AppConfig::default()
        };

        save_config(&config, &paths).expect("save_config");
        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "{step}: {read:?}");
        assert_eq!(loaded.max_log_entries, step);
    }
}

#[test]
fn every_fs_debounce_step_round_trips_through_save_and_load() {
    for &step in &FS_DEBOUNCE_STEPS {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let config = AppConfig {
            fs_debounce_secs: step,
            ..AppConfig::default()
        };

        save_config(&config, &paths).expect("save_config");
        let (loaded, read) = load_config(&paths);

        assert_eq!(read, ConfigRead::AllRead, "{step}: {read:?}");
        assert_eq!(loaded.fs_debounce_secs, step);
    }
}

// RFC-079 D2: `keep_unreadable_copy`'s own naming and byte-fidelity.

#[test]
fn keep_unreadable_copy_preserves_the_original_bytes_exactly() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    let original = b"theme = [this is not valid toml\n".to_vec();
    std::fs::write(&paths.config_file, &original).expect("write original");

    let kept = keep_unreadable_copy(&paths.config_file).expect("keep_unreadable_copy");

    assert_eq!(
        kept,
        paths.config_file.with_file_name("config.toml.unreadable")
    );
    let kept_bytes = std::fs::read(&kept).expect("read kept copy");
    assert_eq!(
        kept_bytes, original,
        "the kept copy must match the original byte for byte"
    );
    let original_still_there =
        std::fs::read(&paths.config_file).expect("original must still be there");
    assert_eq!(
        original_still_there, original,
        "the original file must be untouched"
    );
}

/// RFC-079 D2's "one copy per episode, never one per start": a name already
/// taken on disk (an earlier episode's own kept copy) is never
/// overwritten — the next call gets `-2`, then `-3`.
#[test]
fn keep_unreadable_copy_numbers_a_taken_name() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, b"first episode\n").expect("write first");
    let first = keep_unreadable_copy(&paths.config_file).expect("first keep");
    assert_eq!(
        first,
        paths.config_file.with_file_name("config.toml.unreadable")
    );

    std::fs::write(&paths.config_file, b"second episode\n").expect("write second");
    let second = keep_unreadable_copy(&paths.config_file).expect("second keep");
    assert_eq!(
        second,
        paths.config_file.with_file_name("config.toml.unreadable-2")
    );

    std::fs::write(&paths.config_file, b"third episode\n").expect("write third");
    let third = keep_unreadable_copy(&paths.config_file).expect("third keep");
    assert_eq!(
        third,
        paths.config_file.with_file_name("config.toml.unreadable-3")
    );

    assert_eq!(std::fs::read(&first).unwrap(), b"first episode\n");
    assert_eq!(std::fs::read(&second).unwrap(), b"second episode\n");
    assert_eq!(std::fs::read(&third).unwrap(), b"third episode\n");
}
