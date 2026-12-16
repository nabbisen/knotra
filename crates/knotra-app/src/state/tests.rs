use super::*;

/// RFC-035 R8/Handoff 029 §2.2: the initial `width_mode` must be
/// *derived* from `INITIAL_WINDOW_SIZE`, not a hardcoded default that
/// happens to match today's configured size by accident of enum
/// ordering — this would silently go wrong if `INITIAL_WINDOW_SIZE`
/// (or `main.rs`'s `window::Settings`, which reads the same constant)
/// ever changed without this staying in sync.
#[test]
fn initial_width_mode_is_derived_from_initial_window_size() {
    let state = AppState::new(AppConfig::default());
    assert_eq!(
        state.width_mode,
        WidthMode::from_width(INITIAL_WINDOW_SIZE.width)
    );
}
