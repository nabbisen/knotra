//! RFC-076 stage 2 — the "Add project folder" dialog's search step (D1,
//! D3, D4, D5): state for a folder that is not a project, from the
//! moment the search starts to the moment its list is shown.

use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

use knotra_vcs::model::status::VcsKind;

/// One project the search found, not yet in the workspace — a row the
/// user can tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundRow {
    /// Relative to the chosen folder (the search root), never
    /// canonicalised — the same path the search itself returned.
    pub relative_path: PathBuf,
    pub kind: VcsKind,
    /// Computed by [`disambiguated_names`]; "existing names never
    /// change" (D5) is enforced by never calling it on anything already
    /// in the workspace.
    pub name: String,
    pub ticked: bool,
}

/// A project the search found that the workspace already has
/// (`knotra_vcs::scan::same_folder`), shown but never ticked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlreadyAddedRow {
    pub relative_path: PathBuf,
    pub kind: VcsKind,
    /// The project's own existing name in the workspace — D5: "existing
    /// names never change", so this is read from the workspace, never
    /// recomputed.
    pub name: String,
}

/// Review 332 §3: the RFC gives one line for "stopped by D2's limit" —
/// used for both the folder count and the project count, since either
/// way "choose a smaller folder" is the right advice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchStopReason {
    Limit,
    User,
}

/// What the search found, once it has finished (or stopped).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchOutcome {
    /// Sorted by relative path (the search's own order), ticked by
    /// default.
    pub found: Vec<FoundRow>,
    pub already_added: Vec<AlreadyAddedRow>,
    /// Relative to the chosen folder, sorted.
    pub unreadable: Vec<PathBuf>,
    pub stopped: Option<SearchStopReason>,
}

impl SearchOutcome {
    /// D3: "If the search returns only projects that are already added,
    /// it is not 'nothing found'" (Review 332 §3) — only true emptiness,
    /// nothing found and nothing already there, is "nothing found".
    pub fn is_empty(&self) -> bool {
        self.found.is_empty() && self.already_added.is_empty()
    }

    pub fn ticked_count(&self) -> usize {
        self.found.iter().filter(|r| r.ticked).count()
    }

    pub fn all_ticked(&self) -> bool {
        !self.found.is_empty() && self.found.iter().all(|r| r.ticked)
    }

    /// RFC-081 D7: every project this search found is already in the
    /// workspace — distinct from `is_empty` (nothing at all) and from
    /// "something to tick, none ticked yet".
    pub fn all_already_added(&self) -> bool {
        self.found.is_empty() && !self.already_added.is_empty()
    }
}

/// Where the search is right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchPhase {
    Running { found_so_far: usize },
    Done(SearchOutcome),
}

/// The "Add project folder" dialog's search step — from the moment a
/// non-project folder is chosen to the moment its list is ticked and
/// confirmed (or the dialog is closed, or another search starts).
#[derive(Debug, Clone)]
pub struct SearchState {
    /// The folder the user chose — the search root. Absolute, as chosen,
    /// never canonicalised (§5: "the user sees the paths they chose").
    pub root: PathBuf,
    /// Tags this search apart from any other, so a progress update or a
    /// result that arrives after the dialog closed, or after a newer
    /// search began, can be told apart from the current one and dropped
    /// (§2).
    pub generation: u64,
    pub phase: SearchPhase,
    /// Shared with the blocking task running `scan_for_projects` — set
    /// to stop it early (Stop, or the dialog closing while it runs).
    pub cancelled: Arc<AtomicBool>,
}

impl SearchState {
    pub fn new(root: PathBuf, generation: u64) -> Self {
        Self {
            root,
            generation,
            phase: SearchPhase::Running { found_so_far: 0 },
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }
}

// `cancelled` is deliberately left out of equality: two search states are
// the same state, for every test's purpose, when their visible fields
// agree — the `Arc` it shares with a background task has no meaningful
// notion of "equal" beyond pointer identity, which nothing here needs.
impl PartialEq for SearchState {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root && self.generation == other.generation && self.phase == other.phase
    }
}
impl Eq for SearchState {}

// ---------------------------------------------------------------------------
// D5: names
// ---------------------------------------------------------------------------

/// RFC-076 D5 — the name each found project gets, told apart from every
/// other found project and from every project already in the workspace.
///
/// A name is the folder's own name (its relative path's last component).
/// Two names that would otherwise collide — with each other, or with a
/// name already in the workspace — each gain their parent folder in
/// brackets ("api (team-a)"); if that still collides, as many parent
/// folders as it takes ("api (x/team-a)"). Existing workspace names are
/// never recomputed or changed — they are only the obstacle a found
/// project's own name must not collide with.
///
/// `found_relative_paths` must be in the same order as the rows they
/// name; the returned `Vec` is in that same order.
pub fn disambiguated_names(
    found_relative_paths: &[PathBuf],
    existing_names: &[String],
) -> Vec<String> {
    let components: Vec<Vec<String>> = found_relative_paths
        .iter()
        .map(|p| {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        })
        .collect();

    // How many trailing parent folders (beyond the project's own name)
    // each row's name currently includes. 0 = bare name.
    let mut depth = vec![0usize; components.len()];

    loop {
        let candidates: Vec<String> = (0..components.len())
            .map(|i| name_at_depth(&components[i], depth[i]))
            .collect();

        let mut groups: std::collections::HashMap<&str, Vec<usize>> =
            std::collections::HashMap::new();
        for (i, name) in candidates.iter().enumerate() {
            groups.entry(name.as_str()).or_default().push(i);
        }

        let mut changed = false;
        for (name, idxs) in &groups {
            let collides_with_existing = existing_names.iter().any(|e| e == name);
            if idxs.len() > 1 || collides_with_existing {
                for &i in idxs {
                    // `components[i].len() - 1` is the deepest meaningful
                    // depth (the full ancestor chain); two distinct found
                    // folders always differ somewhere in their full
                    // relative path, so widening every colliding row
                    // always terminates.
                    if components[i].len() > 1 && depth[i] + 1 < components[i].len() {
                        depth[i] += 1;
                        changed = true;
                    }
                }
            }
        }

        if !changed {
            return candidates;
        }
    }
}

/// `components`' own name at `depth`: `depth == 0` is the bare last
/// component; `depth == n` prefixes the `n` folders immediately above it,
/// closest first — "api", then "api (team-a)", then "api (x/team-a)".
fn name_at_depth(components: &[String], depth: usize) -> String {
    let Some((own, ancestors)) = components.split_last() else {
        return String::new();
    };
    if depth == 0 || ancestors.is_empty() {
        return own.clone();
    }
    let take = depth.min(ancestors.len());
    let start = ancestors.len() - take;
    let parents = ancestors[start..].join("/");
    format!("{own} ({parents})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(strs: &[&str]) -> Vec<PathBuf> {
        strs.iter().map(PathBuf::from).collect()
    }

    fn names(strs: &[&str]) -> Vec<String> {
        strs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_collision_uses_the_bare_name() {
        let found = paths(&["team-a/api", "team-b/web"]);
        let got = disambiguated_names(&found, &[]);
        assert_eq!(got, vec!["api".to_owned(), "web".to_owned()]);
    }

    #[test]
    fn two_found_projects_collide_and_both_gain_their_parent() {
        let found = paths(&["team-a/api", "team-b/api"]);
        let got = disambiguated_names(&found, &[]);
        assert_eq!(
            got,
            vec!["api (team-a)".to_owned(), "api (team-b)".to_owned()]
        );
    }

    #[test]
    fn a_found_project_collides_with_the_workspace_and_gains_its_parent() {
        let found = paths(&["team-a/api"]);
        let got = disambiguated_names(&found, &names(&["api"]));
        assert_eq!(got, vec!["api (team-a)".to_owned()]);
    }

    #[test]
    fn a_collision_that_persists_after_one_parent_widens_further() {
        // Two different grandparents, same immediate parent name.
        let found = paths(&["x/team-a/api", "y/team-a/api"]);
        let got = disambiguated_names(&found, &[]);
        assert_eq!(
            got,
            vec!["api (x/team-a)".to_owned(), "api (y/team-a)".to_owned()]
        );
    }

    #[test]
    fn three_way_collision_is_fully_resolved() {
        let found = paths(&["a/svc", "b/svc", "c/svc"]);
        let got = disambiguated_names(&found, &[]);
        assert_eq!(
            got,
            vec![
                "svc (a)".to_owned(),
                "svc (b)".to_owned(),
                "svc (c)".to_owned(),
            ]
        );
    }

    #[test]
    fn a_top_level_project_with_no_parent_at_all_keeps_its_bare_name_even_in_collision() {
        // A project chosen as the search root itself has no parent
        // folder within the search to qualify it with; this shape is not
        // reachable through the real search (which never returns the
        // root alongside other rows), but the function must not panic on
        // a single-component path.
        let found = paths(&["api"]);
        let got = disambiguated_names(&found, &names(&["api"]));
        assert_eq!(got, vec!["api".to_owned()]);
    }
}
