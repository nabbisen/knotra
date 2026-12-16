//! Dependency topology screen state.

use knotra_vcs::{DependencyGraph, FreezeValidation, ImpactWarning};

#[derive(Debug, Clone, Default)]
pub enum TopologyPhase {
    #[default]
    Idle,
    Scanning,
    Ready(DependencyGraph),
}

#[derive(Debug, Default)]
pub struct TopologyState {
    pub phase: TopologyPhase,
}

impl TopologyState {
    /// Compute impact warnings for a set of projects about to be frozen.
    pub fn compute_warnings(
        &self,
        graph: &DependencyGraph,
        freezing: &[String],
    ) -> Vec<ImpactWarning> {
        freezing
            .iter()
            .filter_map(|name| {
                let direct = graph.direct_dependents(name);
                if direct.is_empty() {
                    return None;
                }
                let deps: Vec<String> =
                    direct.iter().map(|e| e.from_project_name.clone()).collect();
                Some(ImpactWarning {
                    frozen_project_name: name.clone(),
                    dependent_projects: deps,
                    is_transitive: false,
                })
            })
            .collect()
    }

    /// Impact warnings for the projects a `FreezeValidation` covers, plus
    /// whether topology data exists to check against at all (RFC-044
    /// D1/D3). `false` means "not checked" — distinct from `true` with an
    /// empty `Vec`, which means "checked, found nothing" — the distinction
    /// R3 requires the Freezer to state. Every entry in `validation` is
    /// already part of the freeze selection (RFC-065 D1), so there is no
    /// `included` filter left to apply here.
    pub fn warnings_for(&self, validation: &FreezeValidation) -> (Vec<ImpactWarning>, bool) {
        match &self.phase {
            TopologyPhase::Ready(graph) => {
                let freezing: Vec<String> = validation
                    .entries
                    .iter()
                    .map(|e| e.project_name.clone())
                    .collect();
                (self.compute_warnings(graph, &freezing), true)
            }
            TopologyPhase::Idle | TopologyPhase::Scanning => (Vec::new(), false),
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;
