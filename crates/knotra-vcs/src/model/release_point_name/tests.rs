use super::*;

#[test]
fn empty_name_is_invalid_character() {
    assert_eq!(
        release_point_name_problem(""),
        Some(NameProblem::InvalidCharacter)
    );
}

#[test]
fn a_space_is_an_invalid_character() {
    assert_eq!(
        release_point_name_problem("v1 2"),
        Some(NameProblem::InvalidCharacter)
    );
}

#[test]
fn a_non_ascii_letter_is_an_invalid_character() {
    assert_eq!(
        release_point_name_problem("v1.0.0リリース"),
        Some(NameProblem::InvalidCharacter)
    );
}

#[test]
fn starting_with_a_dot_is_an_edge_problem() {
    assert_eq!(release_point_name_problem(".v1"), Some(NameProblem::Edges));
}

#[test]
fn starting_with_a_dash_is_an_edge_problem() {
    assert_eq!(release_point_name_problem("-x"), Some(NameProblem::Edges));
}

#[test]
fn ending_with_a_dot_is_an_edge_problem() {
    assert_eq!(release_point_name_problem("x."), Some(NameProblem::Edges));
}

#[test]
fn a_double_dot_is_its_own_problem() {
    assert_eq!(
        release_point_name_problem("a..b"),
        Some(NameProblem::DoubleDot)
    );
}

#[test]
fn ending_with_dot_lock_is_its_own_problem() {
    assert_eq!(
        release_point_name_problem("a.lock"),
        Some(NameProblem::Lock)
    );
}

/// Edges is checked before double dot and `.lock`, matching RFC-081 D4's own
/// order — a name that breaks more than one rule reports the first.
#[test]
fn edges_is_reported_before_double_dot_or_lock() {
    assert_eq!(
        release_point_name_problem("..lock"),
        Some(NameProblem::Edges)
    );
}

#[test]
fn v1_2_3_passes_every_rule() {
    assert_eq!(release_point_name_problem("v1.2.3"), None);
}

#[test]
fn a_b_c_d_passes_every_rule() {
    assert_eq!(release_point_name_problem("a.b_c-d"), None);
}

#[test]
fn a_single_digit_passes_every_rule() {
    assert_eq!(release_point_name_problem("1"), None);
}

#[test]
fn v_dash_1_underscore_0_passes_every_rule() {
    assert_eq!(release_point_name_problem("V-1_0"), None);
}
