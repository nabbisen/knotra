//! §3's "Projects: add" row not already given by
//! `dialog_footer_guard::cases_for_squeeze_check()` — RFC-081 D7's "every
//! project already added" outcome, distinct from both "many found" and
//! "nothing found".

use crate::state::add_project_search::{
    AlreadyAddedRow, SearchOutcome, SearchPhase, SearchState, SearchStopReason,
};
use crate::state::{AddProjectDialog, AddProjectStep, AppState};
use crate::tests::screen_catalogue::entry::Entry;
use knotra_vcs::model::status::VcsKind;

fn add_project_search_everything_already_added() -> AppState {
    let mut state = crate::tests::make_state();
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    let already_added: Vec<AlreadyAddedRow> = (0..3)
        .map(|i| AlreadyAddedRow {
            relative_path: std::path::PathBuf::from(format!("team-{i}/service-{i}")),
            kind: VcsKind::Git,
            name: format!("service-{i}"),
        })
        .collect();
    search.phase = SearchPhase::Done(SearchOutcome {
        already_added,
        ..Default::default()
    });
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });
    state
}

fn add_project_search_stopped(reason: SearchStopReason) -> AppState {
    let mut state = crate::tests::make_state();
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    search.phase = SearchPhase::Done(SearchOutcome {
        stopped: Some(reason),
        ..Default::default()
    });
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new(
            "add-project-search-everything-already-added",
            add_project_search_everything_already_added,
        ),
        Entry::new("add-project-search-stopped-limit", || {
            add_project_search_stopped(SearchStopReason::Limit)
        }),
        Entry::new("add-project-search-stopped-user", || {
            add_project_search_stopped(SearchStopReason::User)
        }),
    ]
}
