//! Every catalogue builder this handoff adds beyond `squeeze_guard` and
//! `dialog_footer_guard`'s own fixtures, one module per theme.

mod change_work_area;
mod changelog;
mod dashboard_and_first_screen;
mod detail_panel_and_resolve;
mod get_latest_and_release_point;
mod history;
mod projects;
mod settings_palette_and_shortcuts;
mod strips_and_banners;
mod workspaces;

use super::entry::Entry;

pub(super) fn all() -> Vec<Entry> {
    let mut v = Vec::new();
    v.extend(dashboard_and_first_screen::entries());
    v.extend(detail_panel_and_resolve::entries());
    v.extend(get_latest_and_release_point::entries());
    v.extend(change_work_area::entries());
    v.extend(history::entries());
    v.extend(settings_palette_and_shortcuts::entries());
    v.extend(workspaces::entries());
    v.extend(projects::entries());
    v.extend(strips_and_banners::entries());
    v.extend(changelog::entries());
    v
}
