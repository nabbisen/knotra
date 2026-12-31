
use iced_test::core::Size;
use knotra_vcs::Workspace;

use super::switcher_menu;
use crate::config::AppConfig;
use crate::state::AppState;

/// RFC-090 Amendment A1 §6 (left from RFC-089's own handoff Amendment
/// A1 §1, which asked for this test and shipped none): the active
/// workspace's own disabled reason must start exactly where that
/// workspace's own name starts, in a real drawn window, at both 100%
/// and 150% zoom — the borderless-row half of the same requirement
/// `context_switch::tests::change_work_area_reason_and_name_share_
/// the_same_left_edge` proves for Change work area's own list.
#[test]
fn workspace_menu_reason_and_name_share_the_same_left_edge() {
    for zoom_percent in [100.0_f32, 150.0_f32] {
        let mut state = AppState::new(AppConfig::default());
        let active = Workspace::new("Main");
        let other = Workspace::new("Side");
        state.all_workspaces = vec![active, other];
        state.active_workspace_idx = 0;
        state.workspace = state.all_workspaces.first().cloned();
        state.workspace_mgr.switcher_open = true;

        let logical =
            crate::tests::headless::logical_size_at_zoom(Size::new(900.0, 700.0), zoom_percent);
        let menu = switcher_menu(&state).expect("switcher_open should show the menu");
        let mut ui = crate::tests::headless::simulator(menu, logical);

        let name_x = ui
            .find("Main")
            .unwrap_or_else(|e| panic!("zoom={zoom_percent}%: workspace name not found: {e}"))
            .bounds()
            .x;
        let reason_x = ui
            .find(state.t("workspace.switcher.reason_current"))
            .unwrap_or_else(|e| panic!("zoom={zoom_percent}%: reason text not found: {e}"))
            .bounds()
            .x;

        assert!(
            (name_x - reason_x).abs() < 0.5,
            "zoom={zoom_percent}%: the reason's left edge ({reason_x:.2}) should match the \
                 active workspace's own name ({name_x:.2})"
        );
    }
}
