//! VCS adapter implementations and the unified `VcsAdapter` interface.

pub mod adapter;
pub(crate) mod command_line;
pub(crate) mod git;
pub(crate) mod jj;

/// RFC-073 Amendment A6 §2: `status_digest()` fails both for a HEAD that
/// names a branch with no commits yet (`peel_to_commit` has nothing to
/// peel to) and for a HEAD that is genuinely unreadable — the two must not
/// be shown the same way, since the first is an ordinary, workable
/// project and the second is a project that needs help. Given
/// `repository_info().head` (endringer 0.33.4), read after `status_digest`
/// has already failed, this returns the branch name for the first case
/// and an explanatory reason for the second — shared by `git.rs` and
/// `jj.rs` so the two backends cannot independently decide this
/// distinction differently.
pub(crate) fn unborn_branch_or_read_error(
    head: Option<endringer_core::types::HeadState>,
) -> Result<String, &'static str> {
    match head {
        Some(endringer_core::types::HeadState::Unborn {
            branch: Some(branch),
        }) => Ok(branch),
        _ => Err("HEAD is unreadable"),
    }
}

/// RFC-089 Amendment A4 §2, corrected by Amendment A5 §1: the text for a
/// `read_error` built from a command that failed — never an empty
/// `String`. `stderr` alone, trimmed, is empty for a real command that
/// still fails with nothing printed (both Git and jj do this); when it is,
/// this names `program` and the exit code instead, in plain words rather
/// than `{code:?}`'s own `Some(1)`/`None` — which is how Rust prints a
/// value, not something a user reading Resolve's screen would understand.
pub(crate) fn command_failure_text(program: &str, stderr: &[u8], code: Option<i32>) -> String {
    let stderr = String::from_utf8_lossy(stderr).trim().to_owned();
    if !stderr.is_empty() {
        return stderr;
    }
    match code {
        Some(code) => format!("{program} failed with exit code {code}"),
        None => format!("{program} was stopped before it finished"),
    }
}

#[cfg(test)]
mod tests;
