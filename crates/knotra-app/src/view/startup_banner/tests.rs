use super::*;
use crate::config::AppConfig;
use iced_test::core::Size;
use knotra_ui::i18n::Locale;

/// RFC-079 Amendment A1 (F4): every real `AppConfig` field is in
/// `FIELDS_WITH_SETTINGS_LABEL` or `FIELDS_WITH_NO_SETTINGS_LABEL` --
/// checked against those two lists directly (not through
/// `settings_label_key`'s return value), the same TOML-serialization
/// instrument D1's own `every_appconfig_field_falls_back_on_its_own_
/// when_malformed` uses to list every key. Because this checks the
/// lists and not the function, a `_ => None` wildcard left in
/// `settings_label_key` cannot hide a gap from it.
#[test]
fn settings_label_key_covers_every_appconfig_field() {
    // `non_default_config`, not `AppConfig::default()`: an `Option`
    // field left at its own `None` default is omitted from the
    // serialized table entirely, undercounting the real field list
    // (`AppConfig::default()` alone serializes to only 12 keys, not
    // the real 15 -- found by running this exact test).
    let table = toml::Value::try_from(crate::config::tests::non_default_config())
        .expect("non_default_config always serializes")
        .as_table()
        .expect("AppConfig serializes to a table")
        .clone();
    let keys: Vec<String> = table.keys().cloned().collect();
    assert!(
        keys.len() >= 14,
        "found only {} AppConfig keys -- serialization is broken",
        keys.len()
    );

    for key in &keys {
        let has_label = FIELDS_WITH_SETTINGS_LABEL.iter().any(|(f, _)| f == key);
        let is_internal = FIELDS_WITH_NO_SETTINGS_LABEL.contains(&key.as_str());
        assert!(
            has_label || is_internal,
            "AppConfig field {key:?} is in neither FIELDS_WITH_SETTINGS_LABEL nor \
             FIELDS_WITH_NO_SETTINGS_LABEL -- give it a real Settings label or name it \
             internal explicitly (Review 357 F4)"
        );
    }
}

fn state_with(locale: Locale, read: ConfigRead) -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    state.config_read = read;
    state
}

#[test]
fn en_shows_the_partly_unread_sentence_with_settings_labels() {
    let state = state_with(
        Locale::En,
        ConfigRead::PartlyFellBack(vec!["theme", "zoom_percent", "last_project_parent"]),
    );
    let expected = crate::placeholders::fill(
        state.t("startup.settings_partly_unread"),
        &[(
            "names",
            &crate::placeholders::join_list(
                &[
                    state.t("settings.theme_label"),
                    state.t("settings.zoom_label"),
                    state.t("startup.internal_value"),
                ],
                state.t("plain.list_separator"),
            ),
        )],
    );

    let mut ui =
        crate::tests::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
    assert!(
        ui.find(expected.as_str()).is_ok(),
        "expected to find {expected:?}"
    );
}

#[test]
fn ja_shows_the_same_sentence_translated() {
    let state = state_with(Locale::Ja, ConfigRead::PartlyFellBack(vec!["theme"]));
    let expected = crate::placeholders::fill(
        state.t("startup.settings_partly_unread"),
        &[("names", state.t("settings.theme_label"))],
    );

    let mut ui =
        crate::tests::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
    assert!(
        ui.find(expected.as_str()).is_ok(),
        "expected to find {expected:?}"
    );
}

/// RFC-079 Amendment A1 (F2): case b (`ConfigRead::Unreadable`) never
/// writes until Read again or Use default settings succeeds, so the
/// session-only sentence belongs there every time -- not only once
/// `config_session_only` has separately become true. On the baseline
/// (`6024fe7`) this failed: `config_session_only` defaults to `false`,
/// and nothing in case b ever set it.
#[test]
fn case_b_always_shows_the_session_only_sentence_in_both_languages() {
    for locale in [Locale::En, Locale::Ja] {
        let state = state_with(locale, ConfigRead::Unreadable("boom".to_owned()));
        assert!(
            !state.config_session_only,
            "this test must not rely on config_session_only being set"
        );
        let expected = state.t("startup.settings_session_only");

        let mut ui = crate::tests::headless::simulator(
            super::view(&state).unwrap(),
            Size::new(1000.0, 600.0),
        );
        assert!(
            ui.find(expected).is_ok(),
            "{locale:?}: expected to find the session-only sentence {expected:?}"
        );
    }
}

#[test]
fn no_parser_text_appears_before_show_details() {
    let distinctive = "TOML parse error at line 1, column 10: this exact text";
    let mut state = state_with(Locale::En, ConfigRead::Unreadable(distinctive.to_owned()));

    let mut ui =
        crate::tests::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
    assert!(
        ui.find(distinctive).is_err(),
        "the parser's own text must not appear before Show details is opened"
    );
    drop(ui);

    state.startup_banner_details_open = true;
    let mut ui =
        crate::tests::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
    assert!(
        ui.find(distinctive).is_ok(),
        "the parser's own text must appear, unchanged, once Show details is open"
    );
}

#[test]
fn dismissed_hides_the_banner_entirely() {
    let mut state = state_with(Locale::En, ConfigRead::Unreadable("boom".to_owned()));
    assert!(super::view(&state).is_some());

    state.config_banner_closed = true;
    assert!(
        super::view(&state).is_none(),
        "x must hide the banner for the rest of this run"
    );
}

/// RFC-079 D4: the workspace-unreadable sentence names the count, and
/// each file's own path/error line (`persistence::load_workspaces`'s
/// own combined string) appears only under Show details.
#[test]
fn workspace_unreadable_shows_the_count_and_each_file_under_details() {
    let mut state = state_with(Locale::En, ConfigRead::AllRead);
    let first = "/tmp/workspaces/a.toml: parse error: unexpected token".to_owned();
    let second = "/tmp/workspaces/b.toml: read error: permission denied".to_owned();
    state.workspace_unreadable = vec![first.clone(), second.clone()];

    let expected =
        crate::placeholders::fill(state.t("startup.workspace_unreadable"), &[("n", "2")]);
    let mut ui =
        crate::tests::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
    assert!(
        ui.find(expected.as_str()).is_ok(),
        "expected to find {expected:?}"
    );
    assert!(ui.find(first.as_str()).is_err());
    assert!(ui.find(second.as_str()).is_err());
    drop(ui);

    state.startup_banner_details_open = true;
    let mut ui =
        crate::tests::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
    assert!(
        ui.find(first.as_str()).is_ok(),
        "{first} must appear under Show details"
    );
    assert!(
        ui.find(second.as_str()).is_ok(),
        "{second} must appear under Show details"
    );
}

/// D3's own test: at 150% in an 800x600 window, in Japanese, the
/// list's first heading lies wholly below the banner, and the
/// banner's own controls lie wholly inside the window -- measured via
/// `iced_test::Simulator::find(...).bounds()` (a drawn box, not an
/// eyeballed one), the same instrument `label_overflow_guard.rs`
/// already uses for this exact class of claim.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner -- the widths/heights this test measures would be some \
              other font's elsewhere"
)]
fn at_150_percent_in_800x600_japanese_the_heading_clears_the_banner() {
    let mut state = state_with(Locale::Ja, ConfigRead::Unreadable("boom".to_owned()));
    let alpha = knotra_vcs::Project::new("alpha", "/tmp");
    // RFC-073 A8 handoff D21: a project with no status read yet is
    // its own calm `Loading` tier now, not `NeedsHelp` — mark its
    // folder missing instead, so the "Needs attention (1)" heading
    // this test uses as its landmark still appears.
    state.missing_projects.insert(alpha.id.clone());
    state.workspace = Some(knotra_vcs::model::workspace::Workspace {
        projects: vec![alpha],
        ..knotra_vcs::model::workspace::Workspace::new("Test")
    });

    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
    crate::tests::headless::resize(&mut state, logical);

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);

    let heading = format!("{} (1)", state.t("tier.needs_attention"));
    let heading_top = ui
        .find(heading.as_str())
        .expect("the needs-attention heading")
        .bounds()
        .y;

    // RFC-079 Amendment A2 (G4): by id, not by the control's own
    // label text -- Review 358 found the previous round's own
    // `ui.find(text)` measures the *label*'s bounds, not the
    // *button*'s (`make_control`'s id sits on the outer control,
    // sized by `BUTTON_HEIGHT`/padding, well past the label alone),
    // so the drawn box this test's own doc comment claims to use was
    // never actually drawn around the real control.
    let read_again_bounds = ui
        .find(iced_test::selector::id(
            crate::view::ids::startup_banner::read_again(),
        ))
        .expect("Read again")
        .bounds();
    let use_defaults_bounds = ui
        .find(iced_test::selector::id(
            crate::view::ids::startup_banner::use_defaults(),
        ))
        .expect("Use default settings")
        .bounds();
    // RFC-079 Amendment A1 (F6): the actions are drawn inside the
    // banner's own box now, not in a row underneath it -- measured
    // against the box's own bounds (`BOXED_NOTICE_ID`), not inferred.
    let banner_bounds = ui
        .find(iced_test::selector::id(knotra_ui::widget::BOXED_NOTICE_ID))
        .expect("the banner's own boxed container")
        .bounds();

    let banner_bottom = read_again_bounds.y.max(use_defaults_bounds.y)
        + read_again_bounds.height.max(use_defaults_bounds.height);

    assert!(
        heading_top >= banner_bottom,
        "the heading (y={heading_top}) must lie wholly below the banner \
         (bottom={banner_bottom})"
    );
    for (name, b) in [
        ("Read again", read_again_bounds),
        ("Use default settings", use_defaults_bounds),
    ] {
        assert!(
            b.x >= 0.0 && b.x + b.width <= logical.width,
            "{name} must lie wholly inside the window's width ({logical:?}): {b:?}"
        );
        assert!(
            b.y >= 0.0 && b.y + b.height <= logical.height,
            "{name} must lie wholly inside the window's height ({logical:?}): {b:?}"
        );
        assert!(
            b.x >= banner_bounds.x
                && b.x + b.width <= banner_bounds.x + banner_bounds.width
                && b.y >= banner_bounds.y
                && b.y + b.height <= banner_bounds.y + banner_bounds.height,
            "{name} ({b:?}) must lie wholly inside the banner's own box ({banner_bounds:?})"
        );
    }
}

/// RFC-079 Amendment A2 (G1): at 533x400 logical (800x600 at 150%),
/// in Japanese, case b with details closed, no control is ever
/// squeezed to zero width -- the actions row wraps instead of
/// shrinking a control, and dismiss sits in its own slot outside
/// that row entirely (G2), so it can never be squeezed by the
/// actions at all. Every control found **by id** (G4's own lesson: a
/// label's own bounds are not the button's). "Not squeezed" is
/// measured, not assumed: each control's width here must be at
/// least its own natural width, measured the same way at a window
/// wide enough that nothing wraps. On the baseline (`e6ba4e2`) `×`
/// measured zero width at this size (Review 358 G1's own finding).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner -- the widths/heights this test measures would be some \
              other font's elsewhere"
)]
fn at_533x400_japanese_case_b_no_control_is_squeezed() {
    let state = state_with(Locale::Ja, ConfigRead::Unreadable("boom".to_owned()));
    assert!(!state.startup_banner_details_open);

    let controls = [
        (
            "Show details",
            crate::view::ids::startup_banner::show_details(),
        ),
        ("Read again", crate::view::ids::startup_banner::read_again()),
        (
            "Use default settings",
            crate::view::ids::startup_banner::use_defaults(),
        ),
        ("x (dismiss)", crate::view::ids::startup_banner::dismiss()),
    ];

    // A window wide enough that nothing wraps -- each control's own
    // natural width, the floor the narrow window below must never
    // go under.
    let mut wide =
        crate::tests::headless::simulator(super::view(&state).unwrap(), Size::new(2000.0, 400.0));
    let natural_widths: Vec<f32> = controls
        .iter()
        .map(|(name, id)| {
            wide.find(iced_test::selector::id(id.clone()))
                .unwrap_or_else(|_| panic!("{name} not found at the wide window"))
                .bounds()
                .width
        })
        .collect();

    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
    let mut ui = crate::tests::headless::simulator(super::view(&state).unwrap(), logical);
    let banner_bounds = ui
        .find(iced_test::selector::id(knotra_ui::widget::BOXED_NOTICE_ID))
        .expect("the banner's own boxed container")
        .bounds();

    for ((name, id), natural_width) in controls.iter().zip(natural_widths) {
        let b = ui
            .find(iced_test::selector::id(id.clone()))
            .unwrap_or_else(|_| panic!("{name} not found at 533x400"))
            .bounds();
        assert!(
            b.width >= natural_width,
            "{name} must not be squeezed below its own natural width \
             ({natural_width}): {b:?}"
        );
        assert!(
            b.x >= 0.0 && b.x + b.width <= logical.width,
            "{name} must lie wholly inside the window's width ({logical:?}): {b:?}"
        );
        assert!(
            b.y >= 0.0 && b.y + b.height <= logical.height,
            "{name} must lie wholly inside the window's height ({logical:?}): {b:?}"
        );
        assert!(
            b.x >= banner_bounds.x
                && b.x + b.width <= banner_bounds.x + banner_bounds.width
                && b.y >= banner_bounds.y
                && b.y + b.height <= banner_bounds.y + banner_bounds.height,
            "{name} ({b:?}) must lie wholly inside the banner's own box ({banner_bounds:?})"
        );
    }
}
