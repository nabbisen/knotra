use super::refresh_auto_choice_label;
use crate::{config::AppConfig, state::AppState};

/// RFC-073 D12: every one of `REFRESH_AUTO_STEPS`' five values has its
/// own named choice — `refresh_auto_choice_label`'s match is an
/// `unreachable!()` away from panicking on the sixth, so this proves
/// the five that exist today all resolve, rather than trusting the
/// match arms by eye.
#[test]
fn refresh_auto_choice_label_covers_every_step() {
    let state = AppState::new(AppConfig::default());
    for &secs in &crate::config::REFRESH_AUTO_STEPS {
        let label = refresh_auto_choice_label(&state, secs);
        assert!(!label.is_empty(), "secs={secs}");
    }
}
