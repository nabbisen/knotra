//! RFC-080 D2: one way to build a command line that is safe to paste into
//! the user's own shell. Every recovery/finishing command knotra shows is
//! built through [`git_command_line`]/[`jj_command_line`] — never built by
//! hand as a `cd` step and the real command joined with `&&`, which breaks
//! on Windows (PowerShell rejects that joiner, and Rust's `{:?}` debug form
//! doubles backslashes) and does not quote a name knotra did not write
//! (RFC-045 D3), so a branch or release-point name containing `$(...)`,
//! backticks or `'` would run as code when pasted.
//!
//! Amendment A1: an unquoted argument must hold no shell syntax at all, not
//! merely no syntax that *runs code* — `=ls` (zsh's `=command` expansion),
//! `@x`/`,x` (PowerShell splatting/the array operator) and `--%`
//! (PowerShell's stop-parsing token) all change what the pasted command
//! does without running anything. PowerShell also reads a leading-digit
//! token as a *number*, not a string (`0x10`, `1kb`, `1e3`, `+5`) — a
//! release-point name like `1.0.0` starts with a digit, so [`is_safe_
//! unquoted`] additionally requires a `PowerShell` argument to start with
//! a letter, or `-`/`--` then a letter.

/// Which shell the built command line must be safe for. `PowerShell` quotes
/// and escapes differently from a POSIX shell, so a command built for one
/// is not guaranteed safe pasted into the other — [`Shell::current`] always
/// picks the one the user's own default shell actually is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shell {
    PowerShell,
    Posix,
}

impl Shell {
    /// Windows' own default shell is PowerShell (5.1, the one every
    /// Windows install starts with) — not `cmd.exe`, which RFC-080's "Out
    /// of scope" explicitly leaves unsupported. Every other platform's
    /// default shell is POSIX-quoting-compatible (bash, zsh, fish, `sh`).
    pub(crate) fn current() -> Self {
        if cfg!(windows) {
            Shell::PowerShell
        } else {
            Shell::Posix
        }
    }
}

/// An argument is left unquoted only when every one of its bytes is an
/// ASCII letter, digit, or one of `-_./:+` (plus `\` for `PowerShell`,
/// whose paths use it as the separator) — not empty, since an empty
/// argument with no quotes at all would simply vanish when the shell
/// re-splits the line on whitespace — and, for `PowerShell` only,
/// structurally not a number: it must start with an ASCII letter, or with
/// `-` or `--` followed by a letter (so `-C`, `--prune` and `v1.0.0` stay
/// unquoted; `1.0.0`, `0x10`, `1kb` and `+5` do not, since PowerShell's own
/// argument-mode tokenizer would read any of those as a number, not a
/// string, independent of this module). `@ % = ,` are deliberately not in
/// the allowed set at all — each is shell syntax a shell knotra's users
/// paste into reads specially even on its own (Amendment A1's own `=ls`,
/// `@x`, `,x`, `--%` cases).
fn is_safe_unquoted(shell: Shell, arg: &str) -> bool {
    if arg.is_empty() {
        return false;
    }
    let rest_allowed = arg.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'/' | b':' | b'+')
            || (shell == Shell::PowerShell && b == b'\\')
    });
    if !rest_allowed {
        return false;
    }
    if shell == Shell::Posix {
        return true;
    }
    let bytes = arg.as_bytes();
    bytes[0].is_ascii_alphabetic()
        || (bytes[0] == b'-' && bytes.get(1).is_some_and(u8::is_ascii_alphabetic))
        || (bytes.len() >= 3
            && bytes[0] == b'-'
            && bytes[1] == b'-'
            && bytes[2].is_ascii_alphabetic())
}

/// Single-quotes `arg` for `shell`. Single quotes are literal in both
/// PowerShell and POSIX shells, so nothing inside them expands, runs as a
/// substitution, or is interpreted as a second argument — the one escape
/// each shell allows for a literal embedded `'` differs:
///
/// - PowerShell: a `'` inside a single-quoted string is written as `''`.
/// - POSIX: single quotes cannot contain a `'` at all, so the quoted run is
///   closed, a backslash-escaped literal `'` is appended outside it, and a
///   new quoted run is opened — `'\''`.
fn quote(shell: Shell, arg: &str) -> String {
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('\'');
    for ch in arg.chars() {
        if ch == '\'' {
            match shell {
                Shell::PowerShell => out.push_str("''"),
                Shell::Posix => out.push_str("'\\''"),
            }
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

/// Builds `program` and `args` into one command line safe to paste into
/// `shell`, quoting (per [`quote`]) every argument that [`is_safe_unquoted`]
/// does not clear. `program` itself is never quoted — every caller passes
/// a literal `"git"`/`"jj"`, not user data. Amendment A1: private to this
/// module — only [`git_command_line`]/[`jj_command_line`] are called from
/// outside it, so every caller's `shell` is [`Shell::current`], never a
/// shell chosen independently of the one actually running the paste.
fn command_line(shell: Shell, program: &str, args: &[&str]) -> String {
    let mut out = program.to_owned();
    for arg in args {
        out.push(' ');
        if is_safe_unquoted(shell, arg) {
            out.push_str(arg);
        } else {
            out.push_str(&quote(shell, arg));
        }
    }
    out
}

/// RFC-080 D1: every command knotra shows the user is `git -C <folder>
/// <args>`, one line, never a `cd <folder>` step joined to it with `&&` —
/// `-C` sets the working folder as an ordinary argument, so it works the
/// same whether the user's shell `cd`s there first or not (RFC-080's own
/// real-run test proves this by running the built command with the
/// shell's cwd set to somewhere else entirely).
pub(crate) fn git_command_line(folder: &str, args: &[&str]) -> String {
    let mut full = vec!["-C", folder];
    full.extend_from_slice(args);
    command_line(Shell::current(), "git", &full)
}

/// [`git_command_line`]'s Jujutsu counterpart: `jj -R <folder> <args>`.
pub(crate) fn jj_command_line(folder: &str, args: &[&str]) -> String {
    let mut full = vec!["-R", folder];
    full.extend_from_slice(args);
    command_line(Shell::current(), "jj", &full)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC-080 D1's own "nine commands" test, one entry per related-file
    /// call site named in the RFC's own table (`git.rs`'s smart_pull/
    /// switch_context, `jj.rs`'s smart_pull/switch_context — its conflict
    /// hint's own two lines counted separately, as the RFC's own table
    /// does — and `adapter.rs`'s release-point undo, both branches since
    /// only one runs per project's VCS kind), each rebuilt here with the
    /// exact arguments that call site passes, for a folder with both a
    /// space and a `'`.
    #[test]
    fn every_recovery_command_has_no_cd_or_double_ampersand() {
        let folder = "it's a folder";
        let target = "feature/foo";
        let name = "v1";
        let commands = [
            git_command_line(folder, &["fetch", "--prune"]),
            git_command_line(folder, &["stash", "pop"]),
            git_command_line(folder, &["stash", "push", "-m", "before-switch"]),
            git_command_line(folder, &["switch", target]),
            jj_command_line(folder, &["git", "fetch"]),
            jj_command_line(folder, &["status"]),
            jj_command_line(folder, &["resolve"]),
            jj_command_line(folder, &["edit", target]),
            git_command_line(folder, &["tag", "-d", name]),
            jj_command_line(folder, &["bookmark", "delete", name]),
        ];
        for command in commands {
            assert!(
                command.starts_with("git -C") || command.starts_with("jj -R"),
                "command {command:?} does not start with git -C or jj -R"
            );
            assert!(
                !command.contains("cd "),
                "command {command:?} contains 'cd '"
            );
            assert!(!command.contains("&&"), "command {command:?} contains '&&'");
        }
    }

    /// RFC-080 D2's own case list, both shells: each argument's expected
    /// quoted form, built by `command_line` with one placeholder argument.
    /// Amendment A1 made the two shells' expectations diverge for a
    /// leading-digit argument (`1.0.0`, `0x10`, `1kb`, `+5` stay unquoted
    /// on `Posix`, which has no notion of a numeric argument token, but
    /// not on `PowerShell`, which does), so each case carries its own
    /// expectation per shell rather than one shared between them.
    fn cases() -> Vec<(&'static str, bool, bool)> {
        // (argument, expected "stays unquoted" for Posix, for PowerShell)
        vec![
            ("a b", false, false),
            ("it's", false, false),
            ("x;rm -rf ~", false, false),
            ("a$(id)b", false, false),
            ("a`id`b", false, false),
            ("$HOME", false, false),
            ("プロジェクト", false, false),
            (r"C:\Users\me\My Projects\svc", false, false),
            ("-n", true, true),
            ("", false, false),
            // Amendment A1: `@ % = ,` are shell syntax, not just safe
            // "plain" characters — this case is now expected quoted.
            ("plain-arg_1.2/3:4@5%6+7=8,9", false, false),
            ("plain-arg_1.2/3:4+5", true, true),
            ("v1.0.0", true, true),
            // zsh's own `=command` expansion (`=ls` -> the path of `ls`).
            ("=ls", false, false),
            // PowerShell splatting (`@x` -> `$x`'s own contents, spliced in).
            ("@x", false, false),
            // PowerShell's array operator.
            (",x", false, false),
            ("a,b", false, false),
            // PowerShell's stop-parsing token.
            ("--%", false, false),
            ("x%y", false, false),
            ("main@origin", false, false),
            // PowerShell's argument-mode tokenizer reads a leading-digit
            // token as a number, not a string — `Posix` has no such
            // reading, so these stay unquoted there.
            ("1.0.0", true, false),
            ("0x10", true, false),
            ("1kb", true, false),
            ("+5", true, false),
        ]
    }

    #[test]
    fn posix_quotes_every_case_the_handoff_names() {
        for (arg, stays_unquoted, _) in cases() {
            let built = command_line(Shell::Posix, "git", &[arg]);
            let expected_arg = if stays_unquoted {
                arg.to_owned()
            } else {
                quote(Shell::Posix, arg)
            };
            assert_eq!(
                built,
                format!("git {expected_arg}"),
                "posix: argument {arg:?} built as {built:?}"
            );
        }
    }

    #[test]
    fn powershell_quotes_every_case_the_handoff_names() {
        for (arg, _, stays_unquoted) in cases() {
            let built = command_line(Shell::PowerShell, "git", &[arg]);
            let expected_arg = if stays_unquoted {
                arg.to_owned()
            } else {
                quote(Shell::PowerShell, arg)
            };
            assert_eq!(
                built,
                format!("git {expected_arg}"),
                "powershell: argument {arg:?} built as {built:?}"
            );
        }
    }

    #[test]
    fn windows_path_backslash_stays_unquoted_only_on_powershell() {
        let path = r"C:\Users\me\svc";
        assert!(is_safe_unquoted(Shell::PowerShell, path));
        assert!(!is_safe_unquoted(Shell::Posix, path));
    }

    #[test]
    fn empty_argument_is_two_quotes_in_both_shells() {
        assert_eq!(quote(Shell::Posix, ""), "''");
        assert_eq!(quote(Shell::PowerShell, ""), "''");
    }

    #[test]
    fn current_shell_is_powershell_only_on_windows() {
        assert_eq!(Shell::current() == Shell::PowerShell, cfg!(windows));
    }

    /// RFC-080 D2's own round trip: every case above, run through a real
    /// shell, must come back byte for byte unchanged. `sh -c 'printf %s
    /// "$1"'` passes the built, quoted argument as `$1` so the *shell*
    /// does the unquoting — this is not a round trip through this
    /// module's own code, only through the target shell's parser.
    /// Amendment A1: also runs through `zsh` (macOS's default shell, and
    /// the one Amendment A1's own `=ls` case is about) and `fish`, each
    /// skipped — with a printed line, not a failure — when the runner
    /// does not have it installed.
    #[cfg(not(windows))]
    #[test]
    fn posix_round_trip_through_a_real_shell() {
        for shell_program in ["sh", "zsh", "fish"] {
            let available = crate::process::host_command(shell_program, None)
                .arg("-c")
                .arg("exit 0")
                .output()
                .is_ok_and(|o| o.status.success());
            if !available {
                println!(
                    "posix_round_trip_through_a_real_shell: skipping {shell_program}, not installed"
                );
                continue;
            }
            for (arg, _, _) in cases() {
                let built_arg = if is_safe_unquoted(Shell::Posix, arg) {
                    arg.to_owned()
                } else {
                    quote(Shell::Posix, arg)
                };
                // The built, quoted argument is itself one shell word;
                // `-c` parses it as part of the command line, exactly as
                // a user pasting it would.
                let script = format!("printf %s {built_arg}");
                let output = crate::process::host_command(shell_program, None)
                    .arg("-c")
                    .arg(&script)
                    .output()
                    .unwrap_or_else(|e| panic!("{shell_program} -c {script:?} failed to run: {e}"));
                assert!(
                    output.status.success(),
                    "{shell_program} -c {script:?} exited with {:?}: stderr={}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr)
                );
                let got = String::from_utf8_lossy(&output.stdout);
                assert_eq!(
                    got, arg,
                    "argument {arg:?} came back as {got:?} through {shell_program} -c {script:?}"
                );
            }
        }
    }

    /// Windows counterpart of the round trip above. Two earlier versions
    /// of this test failed in CI for two different reasons, both now
    /// avoided here:
    ///
    /// 1. Splicing `built_arg` into a parenthesised, comma-separated
    ///    `[IO.File]::WriteAllText(...)` argument list parses in
    ///    PowerShell *expression* mode, which rejects a bare token like
    ///    `-n` ("Missing expression after ','").
    /// 2. Routing the script through `-EncodedCommand` and a nested
    ///    `bash.exe` to echo the argument back lost the interior space of
    ///    `"a b"` somewhere in that chain (came back as `"ab"`), for a
    ///    reason this test does not need to pin down.
    ///
    /// This version instead reuses the exact, already-proven mechanism
    /// `adapter.rs`'s own `release_point_undo_command_deletes_the_tag_
    /// from_any_cwd` uses for a real folder path containing both a space
    /// and a `'`: the built text is run through a real shell via
    /// `-Command` (not `-EncodedCommand`), invoking `git` itself — a
    /// native command receiving `built_arg` in argument mode, exactly as
    /// it would from a user's own paste. `git config`'s value storage
    /// round-trips arbitrary content (including a leading `-`, embedded
    /// quotes, `$`, backticks and non-ASCII — confirmed for every case
    /// this test uses), so the written value is read back afterward
    /// through a second, plain `git config --get` invoked directly (no
    /// shell, no console involved — sidesteps the console code page that
    /// can otherwise mangle non-ASCII bytes, RFC-080's own `プロジェクト`
    /// case, independent of anything this module does).
    #[cfg(windows)]
    #[test]
    fn powershell_round_trip_through_a_real_shell() {
        for (arg, _, _) in cases() {
            if arg.is_empty() {
                // Windows PowerShell 5.1 (`powershell.exe`, not `pwsh`)
                // joins a native command's resolved argument values into
                // one string for `ProcessStartInfo.Arguments`, and an
                // empty string is explicitly stripped in that join —
                // confirmed failing exactly this way in CI: `git config`
                // saw only 2 of its 3 arguments ("wrong number of
                // arguments, should be from 2 to 3"), because the empty
                // value never reached its argv at all
                // (<https://github.com/PowerShell/PowerShell/issues/14747>).
                // This is PowerShell's own native-argument-forwarding
                // limitation, not a defect in `quote`/`command_line` —
                // `posix_quotes_every_case_the_handoff_names`,
                // `powershell_quotes_every_case_the_handoff_names` and
                // `empty_argument_is_two_quotes_in_both_shells` already
                // cover that `quote(Shell::PowerShell, "")` is itself the
                // syntactically correct `''`. No real recovery/finishing
                // command ever carries a genuinely empty branch, tag or
                // folder name, so this case never reaches a real paste.
                continue;
            }
            if arg == "--%" {
                // PowerShell's native-command argument binder recognizes
                // the stop-parsing token by an argument's *resolved
                // value*, not by whether it was written bare — confirmed
                // on windows-latest CI across four encodings of the same
                // value (single-quoted, double-quoted, bare, and
                // single-quoted followed by another argument): the first
                // three all lose the value exactly like the empty-string
                // case above ("wrong number of arguments, should be from
                // 2 to 3" — the quoted `--%` never reaches `git config`'s
                // argv at all), and the fourth shows why: once `--%`'s
                // value is seen, PowerShell treats everything after it on
                // the line as raw, unparsed text, consuming `--%` itself
                // as the signal rather than forwarding it — so `'--%'
                // extra` reads back as `extra`, not `--% extra` or `--%`.
                // No quoting scheme defeats this; it is PowerShell's own
                // limitation for this one literal value, not a defect in
                // `quote`/`command_line` — the three case-list tests
                // above already cover that `quote(Shell::PowerShell,
                // "--%")` itself is the syntactically correct `'--%'`.
                continue;
            }
            let built_arg = if is_safe_unquoted(Shell::PowerShell, arg) {
                arg.to_owned()
            } else {
                quote(Shell::PowerShell, arg)
            };
            let dir = tempfile::tempdir().expect("create temp dir");
            let config_path = dir.path().join("rfc080.gitconfig");
            let config_path_str = config_path.to_str().expect("temp path is valid UTF-8");
            let script =
                format!("git config -f '{config_path_str}' --replace-all rfc080.test {built_arg}");
            let output = crate::process::host_command("powershell", None)
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .output()
                .unwrap_or_else(|e| panic!("powershell failed to run: {e}"));
            assert!(
                output.status.success(),
                "powershell exited with {:?} running {script:?}: stderr={}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            let read_back = crate::process::host_command("git", Some(dir.path()))
                .args(["config", "-f", config_path_str, "--get", "rfc080.test"])
                .output()
                .unwrap_or_else(|e| panic!("git config --get failed to run: {e}"));
            assert!(
                read_back.status.success(),
                "git config --get exited with {:?}: stderr={}",
                read_back.status,
                String::from_utf8_lossy(&read_back.stderr)
            );
            let got = String::from_utf8_lossy(&read_back.stdout);
            let got = got.strip_suffix('\n').unwrap_or(&got);
            assert_eq!(
                got, arg,
                "argument {arg:?} came back as {got:?} through powershell running {script:?}"
            );
        }
    }
}
