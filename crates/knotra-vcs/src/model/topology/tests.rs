use super::*;
use crate::model::project::ProjectId;

fn edge(from: &str, to: &str) -> DependencyEdge {
    DependencyEdge {
        from_project_id: ProjectId::new(),
        from_project_name: from.to_owned(),
        to_project_name: to.to_owned(),
        version_req: "^1.0".to_owned(),
        is_path_dep: false,
    }
}

#[test]
fn direct_dependents_found() {
    let g = DependencyGraph {
        edges: vec![
            edge("api", "shared-lib"),
            edge("worker", "shared-lib"),
            edge("api", "other-lib"),
        ],
    };
    let deps = g.direct_dependents("shared-lib");
    assert_eq!(deps.len(), 2);
    let names: Vec<_> = deps.iter().map(|e| e.from_project_name.as_str()).collect();
    assert!(names.contains(&"api"));
    assert!(names.contains(&"worker"));
}

#[test]
fn transitive_dependents_bfs() {
    // api → shared-lib → core-lib
    let g = DependencyGraph {
        edges: vec![edge("api", "shared-lib"), edge("shared-lib", "core-lib")],
    };
    let mut trans = g.transitive_dependents("core-lib");
    trans.sort();
    assert_eq!(trans, vec!["api", "shared-lib"]);
}

#[test]
fn parse_cargo_toml_basic() {
    let toml = r#"
[package]
name = "my-crate"
version = "0.1.0"

[dependencies]
serde = "1"
tokio = { version = "1", features = ["full"] }
local-lib = { path = "../local-lib", version = "0.2" }
"#;
    let manifest = parse_cargo_toml_str(toml).unwrap();
    assert_eq!(manifest.package_name.as_deref(), Some("my-crate"));
    assert_eq!(manifest.dependencies.len(), 3);
    let local = manifest
        .dependencies
        .iter()
        .find(|d| d.name == "local-lib")
        .unwrap();
    assert!(local.is_path);
}

#[test]
fn parse_cargo_toml_workspace() {
    let toml = r#"
[workspace]
members = ["crates/a", "crates/b"]
"#;
    let manifest = parse_cargo_toml_str(toml).unwrap();
    assert_eq!(manifest.workspace_members.len(), 2);
}

#[test]
fn impact_warning_description() {
    let w = ImpactWarning {
        frozen_project_name: "shared-lib".to_owned(),
        dependent_projects: vec!["api".to_owned(), "worker".to_owned()],
        is_transitive: false,
    };
    assert!(w.description().contains("shared-lib"));
    assert!(w.description().contains("api"));
}
