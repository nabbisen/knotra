use super::classify_jj_conflict_output;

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
