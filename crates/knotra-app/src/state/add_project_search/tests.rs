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
