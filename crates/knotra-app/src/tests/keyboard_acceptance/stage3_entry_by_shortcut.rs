use super::{Rig, SIZE, drive, focused_id};
use crate::config::AppConfig;
use crate::message::{Message, ShortcutMessage};
use crate::state::AppState;
use crate::view::ids;

#[test]
fn ctrl_t_opens_freezer_and_focuses_the_name_field_synchronously() {
    let mut state = AppState::new(AppConfig::default());
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::OpenFreezer),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(crate::state::layer::Layer::SaveReleasePoint)
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::freezer::release_name())
    );
}
