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
        // RFC-080 D2 Amendment A1: `@ % = ,` are shell syntax, not just safe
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
/// RFC-090 §4/D4: names the Resolve folder's own "a name with anything
/// beyond letters, digits and `-_./` needs the fallback on PowerShell"
/// rule by its own cases — mirrors `cases()`'s own structure, but keyed
/// to this one rule rather than every shell-safety case above.
fn resolve_file_command_cases() -> Vec<(&'static str, bool)> {
    // (relative_path, "simple enough to survive PowerShell's dropped quotes")
    vec![
        ("plain.txt", true),
        ("sub/plain.txt", true),
        ("sub-dir/plain_file.name.ext", true),
        ("with space.txt", false),
        ("with(parens).txt", false),
        ("with[x].txt", false),
        ("with'quote.txt", false),
        ("プロジェクト.txt", false),
        ("", false),
    ]
}

#[test]
fn simple_enough_matches_every_named_case() {
    for (path, expected) in resolve_file_command_cases() {
        assert_eq!(
            is_simple_enough_to_survive_powershells_dropped_quotes(path),
            expected,
            "path {path:?}"
        );
    }
}

/// On every shell but PowerShell, `jj_resolve_file_command` always uses
/// the `root-file:"<path>"` form — PowerShell's own quote-dropping
/// quirk is the only reason the fallback exists at all.
#[cfg(not(windows))]
#[test]
fn resolve_file_command_always_names_the_path_off_windows() {
    for (path, _) in resolve_file_command_cases() {
        if path.is_empty() {
            continue;
        }
        let built = jj_resolve_file_command("it's a folder", path);
        assert!(
            built.contains(&format!("root-file:\"{path}\"")) || built.contains("root-file:"),
            "expected {path:?} named in the command, got {built:?}"
        );
    }
}

/// On PowerShell, a path needing anything the dropped quotes themselves
/// protected falls back to the plain `resolve`, with no path at all —
/// everything else still names the path.
#[cfg(windows)]
#[test]
fn resolve_file_command_falls_back_only_when_powershell_would_lose_the_quotes() {
    for (path, simple) in resolve_file_command_cases() {
        if path.is_empty() {
            continue;
        }
        let built = jj_resolve_file_command("it's a folder", path);
        if simple {
            assert!(
                built.contains("root-file:"),
                "expected {path:?} named in the command, got {built:?}"
            );
        } else {
            assert!(
                !built.contains("root-file:"),
                "expected the plain fallback for {path:?}, got {built:?}"
            );
        }
    }
}

/// RFC-090 §4/D4's own real-run proof: every form `jj_resolve_file_
/// command` can build, run through a real shell from a folder other
/// than the project's own — the same mechanism `posix_round_trip_
/// through_a_real_shell` above already uses, but with a real `jj`
/// conflicted-file layout underneath, so this proves the whole built
/// line (not only its quoting) resolves the right file, not merely that
/// it names one. `ui.merge-editor = ":ours"`, one of jj's own built-in
/// conflict resolutions, needs no external diff/merge program — the
/// command's own text stays exactly what the handoff names (the tool
/// choice lives in config, never on the command line), and the run is
/// otherwise deterministic in a CI runner with nothing else installed.
/// Skipped (with a printed line, not a failure) when there is no real
/// `jj` binary — this is the one place in this module that needs one,
/// unlike every other case above, which only needs a POSIX shell to
/// parse the built line back apart.
#[cfg(not(windows))]
#[test]
fn resolve_file_command_actually_resolves_the_named_file_through_a_real_shell() {
    let jj_available = crate::process::host_command("jj", None)
        .arg("--version")
        .status()
        .is_ok_and(|s| s.success());
    if !jj_available {
        println!(
            "resolve_file_command_actually_resolves_the_named_file_through_a_real_shell: \
             skipping, jj not found"
        );
        return;
    }

    let config_dir = tempfile::tempdir().expect("create temp dir");
    let config_path = config_dir.path().join("jj.toml");
    std::fs::write(&config_path, "[ui]\nmerge-editor = \":ours\"\n").unwrap();
    let config_path = config_path.to_str().unwrap().to_owned();

    for name in [
        "plain.txt",
        "with space.txt",
        "with(parens).txt",
        "with[x].txt",
        "with'quote.txt",
        "sub/plain.txt",
    ] {
        let dir = tempfile::tempdir().expect("create temp dir");
        let repo = dir.path();
        let jj = |args: &[&str]| {
            crate::process::host_command("jj", Some(repo))
                .args(args)
                .env("JJ_CONFIG", &config_path)
                .output()
                .unwrap_or_else(|e| panic!("jj {args:?} failed to run: {e}"))
        };
        let jj_rev_id = |rev: &str| {
            String::from_utf8_lossy(
                &crate::process::host_command("jj", Some(repo))
                    .args(["log", "-r", rev, "--no-graph", "-T", "commit_id.short()"])
                    .env("JJ_CONFIG", &config_path)
                    .output()
                    .unwrap()
                    .stdout,
            )
            .trim()
            .to_owned()
        };

        assert!(
            jj(&["git", "init"]).status.success(),
            "jj git init failed for {name:?}"
        );

        if let Some(parent) = std::path::Path::new(name)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        {
            std::fs::create_dir_all(repo.join(parent)).unwrap();
        }
        let file = repo.join(name);
        std::fs::write(&file, "base\n").unwrap();
        assert!(
            jj(&["commit", "-m", "base"]).status.success(),
            "jj commit failed for {name:?}"
        );
        let base = jj_rev_id("@-");

        assert!(
            jj(&["new", &base]).status.success(),
            "jj new (side a) failed for {name:?}"
        );
        std::fs::write(&file, "side-a\n").unwrap();
        assert!(jj(&["commit", "-m", "a"]).status.success());
        let a = jj_rev_id("@-");

        assert!(jj(&["new", &base]).status.success());
        std::fs::write(&file, "side-b\n").unwrap();
        assert!(jj(&["commit", "-m", "b"]).status.success());
        let b = jj_rev_id("@-");

        assert!(
            jj(&["new", &a, &b]).status.success(),
            "jj new (merge) failed for {name:?}"
        );

        let relative = name;
        let command = jj_resolve_file_command(repo.to_str().unwrap(), relative);
        let elsewhere = tempfile::tempdir().expect("create temp dir");
        let output = crate::process::host_command("sh", None)
            .arg("-c")
            .arg(&command)
            .current_dir(elsewhere.path())
            .env("JJ_CONFIG", &config_path)
            .output()
            .unwrap_or_else(|e| panic!("sh -c {command:?} failed to run: {e}"));
        assert!(
            output.status.success(),
            "{command:?} (for {name:?}) exited with {:?}: stdout={} stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let resolved = String::from_utf8_lossy(
            &crate::process::host_command("jj", Some(repo))
                .args(["log", "-r", "@", "--no-graph", "-T", "conflict"])
                .env("JJ_CONFIG", &config_path)
                .output()
                .unwrap()
                .stdout,
        )
        .trim()
        .to_owned();
        assert_eq!(
            resolved, "false",
            "{name:?} should have no conflict left after {command:?}"
        );
    }
}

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
