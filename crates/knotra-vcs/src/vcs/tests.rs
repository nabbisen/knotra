use super::*;

/// RFC-089 Amendment A4 §2: "never an empty text" — stderr empty, trimmed
/// down to nothing, or holding only whitespace must all fall back to
/// naming the program and the exit code, not `Some(String::new())`.
#[test]
fn command_failure_text_never_empty() {
    for stderr in [b"".as_slice(), b"  \n\t  "] {
        let text = command_failure_text("jj log", stderr, Some(1));
        assert!(!text.is_empty(), "must not be empty for {stderr:?}");
        assert_eq!(text, "jj log exited with code Some(1)");
    }
}

/// Real stderr text is used as-is, trimmed, exit code ignored.
#[test]
fn command_failure_text_uses_real_stderr_when_present() {
    let text = command_failure_text("jj log", b"  fatal: no such revision\n", Some(1));
    assert_eq!(text, "fatal: no such revision");
}

/// A missing exit code (killed by a signal, or the process never started
/// at all) is still named, via `{:?}`'s own `None` — never swallowed.
#[test]
fn command_failure_text_names_a_missing_exit_code() {
    let text = command_failure_text("git diff", b"", None);
    assert_eq!(text, "git diff exited with code None");
}
