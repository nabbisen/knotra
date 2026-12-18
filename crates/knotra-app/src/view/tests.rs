use super::reason_line;

/// RFC-081 handoff §3's own probed split-history `stderr`, exactly:
/// "The reason line, given the probed split-history `stderr`, is
/// 'fatal: Not possible to fast-forward, aborting.'"
#[test]
fn skips_the_leading_hint_line_for_the_handoff_s_own_probed_split_history_stderr() {
    let stderr = "hint: Diverging branches can't be fast-forwarded, you need to merge or \
                   rebase them.\nfatal: Not possible to fast-forward, aborting.\n";
    assert_eq!(
        reason_line(stderr, None),
        Some("fatal: Not possible to fast-forward, aborting.")
    );
}

#[test]
fn skips_more_than_one_leading_hint_line() {
    let stderr = "hint: one\nhint: two\nfatal: the real reason\n";
    assert_eq!(reason_line(stderr, None), Some("fatal: the real reason"));
}

#[test]
fn falls_back_to_error_message_when_stderr_has_nothing_usable() {
    assert_eq!(
        reason_line("", Some("a missing folder has no command output")),
        Some("a missing folder has no command output")
    );
    assert_eq!(
        reason_line("hint: only advice, no reason\n", Some("the fallback")),
        Some("the fallback")
    );
}

#[test]
fn is_none_when_neither_stderr_nor_error_message_has_anything() {
    assert_eq!(reason_line("", None), None);
    assert_eq!(reason_line("hint: only advice\n", None), None);
}
