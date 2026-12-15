//! RFC-081 D4: one pure function that checks a release-point name (a Git
//! tag / jj bookmark name) as it is typed, so the field can say the exact
//! rule it breaks instead of letting Git refuse it only at Save.
//!
//! The promise is one-way (RFC-081's own Decision 2): knotra never accepts
//! a name Git refuses, but Git also accepts names this function does not
//! (`/`, `+`) — those stay out of scope, since the field's own message
//! already limits names to letters, digits, `.`, `-`, `_`. This module's
//! own oracle test (`knotra-vcs/tests/git_integration.rs`) proves the
//! one-way promise against `git check-ref-format`/`git tag`, and `jj
//! bookmark create` wherever `jj` is installed.

/// The first rule a release-point name breaks. `None` from
/// [`release_point_name_problem`] means knotra accepts the name — and, by
/// this module's own oracle test, so does Git.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// Empty, or contains a character other than `A-Z a-z 0-9 . - _`.
    InvalidCharacter,
    /// Starts with `.` or `-`, or ends with `.`.
    Edges,
    /// Contains `..`.
    DoubleDot,
    /// Ends with `.lock`.
    Lock,
}

impl NameProblem {
    /// The catalog key for this problem's own field message.
    pub fn message_key(self) -> &'static str {
        match self {
            NameProblem::InvalidCharacter => "plain.release.name_invalid",
            NameProblem::Edges => "plain.release.name_edges",
            NameProblem::DoubleDot => "plain.release.name_double_dot",
            NameProblem::Lock => "plain.release.name_lock",
        }
    }
}

/// The first rule `name` breaks, in order: empty, characters, edges,
/// double dot, `.lock` — RFC-081 D4's own order. `None` means every rule
/// passes.
pub fn release_point_name_problem(name: &str) -> Option<NameProblem> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Some(NameProblem::InvalidCharacter);
    }
    if name.starts_with('.') || name.starts_with('-') || name.ends_with('.') {
        return Some(NameProblem::Edges);
    }
    if name.contains("..") {
        return Some(NameProblem::DoubleDot);
    }
    if name.ends_with(".lock") {
        return Some(NameProblem::Lock);
    }
    None
}

#[cfg(test)]
mod tests {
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

    /// Edges is checked before double dot and `.lock`, matching D4's own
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
}
