use super::{classify_jj_conflict_output, parse_conflicted_files_output};

/// RFC-090 Amendment A1 §4: every case `detect_jj_conflict` can
/// actually produce, exercised with no `jj` process at all.
#[test]
fn success_true_reports_a_conflict() {
    let s = classify_jj_conflict_output(true, "true");
    assert!(s.has_conflict);
    assert!(!s.detection_unavailable);
}

#[test]
fn success_false_reports_no_conflict() {
    let s = classify_jj_conflict_output(true, "false");
    assert!(!s.has_conflict);
    assert!(!s.detection_unavailable);
}

#[test]
fn success_with_nothing_is_unavailable() {
    let s = classify_jj_conflict_output(true, "");
    assert!(!s.has_conflict);
    assert!(s.detection_unavailable);
}

#[test]
fn success_with_garbage_is_unavailable() {
    let s = classify_jj_conflict_output(true, "colored-or-garbled-output");
    assert!(!s.has_conflict);
    assert!(s.detection_unavailable);
}

#[test]
fn failure_with_nothing_is_unavailable() {
    let s = classify_jj_conflict_output(false, "");
    assert!(!s.has_conflict);
    assert!(s.detection_unavailable);
}

#[test]
fn failure_with_false_is_still_unavailable() {
    // A failed run is never an answer, even if its stdout happens to
    // say "false" — `jj` can print partial output to stdout and still
    // exit non-zero (e.g. a warning race), and the exit code is the
    // only thing that says whether the read can be trusted at all.
    let s = classify_jj_conflict_output(false, "false");
    assert!(!s.has_conflict);
    assert!(s.detection_unavailable);
}

/// RFC-089 Amendment A4 §2: a name is never trimmed beyond the line
/// terminator `str::lines` already strips — a leading or trailing space
/// in a real file name must survive.
#[test]
fn parse_conflicted_files_output_keeps_leading_and_trailing_spaces() {
    let files = parse_conflicted_files_output(" leading.txt\ntrailing.txt \n");
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, [" leading.txt", "trailing.txt "]);
}

#[test]
fn parse_conflicted_files_output_skips_only_truly_empty_lines() {
    let files = parse_conflicted_files_output("a.txt\n\nb.txt\n");
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.txt", "b.txt"]);
}

#[test]
fn parse_conflicted_files_output_empty_text_is_no_files() {
    assert!(parse_conflicted_files_output("").is_empty());
}
