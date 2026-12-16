use super::*;

#[test]
fn join_list_uses_the_given_separator_not_a_fixed_literal() {
    assert_eq!(join_list(&["a"], ", "), "a");
    assert_eq!(join_list(&["a", "b"], ", "), "a, b");
    assert_eq!(join_list(&["a", "b"], "、"), "a、b");
    assert_eq!(join_list::<&str>(&[], ", "), "");
}

#[test]
fn group_thousands_matches_the_scan_limits_own_folder_count() {
    assert_eq!(group_thousands(0), "0");
    assert_eq!(group_thousands(12), "12");
    assert_eq!(group_thousands(999), "999");
    assert_eq!(group_thousands(1_000), "1,000");
    assert_eq!(
        group_thousands(knotra_vcs::scan::ScanLimits::default().max_folders),
        "100,000"
    );
}

#[test]
fn fill_replaces_every_named_placeholder_once() {
    assert_eq!(
        fill(
            "{done} done. {skipped} skipped.",
            &[("done", "6"), ("skipped", "2")]
        ),
        "6 done. 2 skipped."
    );
}

#[test]
fn fill_leaves_a_template_with_no_matching_placeholder_untouched() {
    assert_eq!(fill("Tab / Shift+Tab", &[("or", "or")]), "Tab / Shift+Tab");
}

#[test]
fn fill_only_replaces_the_first_occurrence_of_each_name() {
    // `replacen(..., 1)`: a template never repeats the same named
    // placeholder twice, so this documents the limit rather than
    // relying on it anywhere.
    assert_eq!(fill("{n} and {n}", &[("n", "1")]), "1 and {n}");
}
