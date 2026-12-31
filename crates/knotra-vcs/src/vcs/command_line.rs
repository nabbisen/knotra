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
    jj_command_line_for(Shell::current(), folder, args)
}

/// [`jj_command_line`], parameterized by an explicit `shell` rather than
/// reading [`Shell::current`] itself — RFC-090 Amendment A1 §2: the one
/// place [`jj_resolve_file_command`] threads its own `shell` all the way
/// through to the final quoting step, so a test can assert both shells'
/// exact built strings on one platform, not only whichever shell happens
/// to be running the test.
fn jj_command_line_for(shell: Shell, folder: &str, args: &[&str]) -> String {
    let mut full = vec!["-R", folder];
    full.extend_from_slice(args);
    command_line(shell, "jj", &full)
}

/// A name with nothing beyond an ASCII letter, digit, or `-_./` — the one
/// shape [`jj_resolve_file_command`]'s own `root-file:"<path>"` form
/// survives PowerShell 5.1's own loss of the wrapping `"` when it starts a
/// program (RFC-090 §4/D4): with those quotes gone, `root-file:name.txt`
/// is still exactly what it was meant to say, since nothing inside it
/// needed them to be told apart from the rest of jj's own fileset-
/// expression grammar. A name with a space, parentheses, `[`, `'`, or
/// anything else outside this set does need them — losing the quotes
/// there changes what jj parses, so [`jj_resolve_file_command`] uses the
/// plain fallback instead, on PowerShell only. This is PowerShell's own,
/// narrower gate — [`needs_jj_syntax_jj_resolve_cannot_express`] is the
/// separate, every-shell one.
fn is_simple_enough_to_survive_powershells_dropped_quotes(relative_path: &str) -> bool {
    !relative_path.is_empty()
        && relative_path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
}

/// True when `relative_path` holds a literal `"` or `\` — RFC-090
/// Amendment A1 §2: either one breaks what `root-file:"<path>"` says,
/// regardless of shell, not only on PowerShell. A `"` closes jj's own
/// fileset-literal early; `\` is jj's own escape character inside that
/// literal, changing what the character after it means — [`jj_resolve_
/// file_command`] uses the plain fallback instead of trying to escape
/// either one, the same choice this module's own doc comment already
/// makes for a shell-quoting `'` (prefer the fallback to a clever escape).
fn needs_jj_syntax_jj_resolve_cannot_express(relative_path: &str) -> bool {
    relative_path.contains('"') || relative_path.contains('\\')
}

/// RFC-090 §4/D4 (completes RFC-089 D7); corrected by Amendment A1 §2. The
/// command that resolves one named conflicted file. `relative_path` is
/// relative to the project's own folder — a bare path alone is not enough,
/// since `jj` reads an unqualified argument as a fileset *expression*,
/// evaluated from the shell's current folder, not as a literal path
/// (`RFC-090`'s own P3) — `root-file:"<path>"` names it as a literal path
/// rooted at the repository instead.
///
/// On Windows, `jj` itself prints a conflicted file's path using `\` as
/// its own separator — turned into `/` first, always safely, since a
/// Windows file name cannot itself contain a literal `\` (Amendment A1
/// §2), so nothing this loses was ever really part of the name.
///
/// Falls back to the plain `jj -R <folder> resolve`, with no path at all
/// (`jj` then opens each file still needing a choice, one by one), when
/// either: the path holds a `"` or `\` no shell's quoting can protect
/// inside jj's own fileset literal ([`needs_jj_syntax_jj_resolve_cannot_
/// express`], every shell); or, on PowerShell only, the path needs
/// anything [`is_simple_enough_to_survive_powershells_dropped_quotes`]'s
/// own quotes protect. Every row in Resolve still shows *a* command this
/// way, even when every row's own command happens to be identical — each
/// still names what to do for its own file, the handoff's own
/// requirement, even where the text shown cannot distinguish one row from
/// another.
pub(crate) fn jj_resolve_file_command(shell: Shell, folder: &str, relative_path: &str) -> String {
    let normalized;
    let relative_path = if shell == Shell::PowerShell {
        normalized = relative_path.replace('\\', "/");
        normalized.as_str()
    } else {
        relative_path
    };
    let needs_fallback = needs_jj_syntax_jj_resolve_cannot_express(relative_path)
        || (shell == Shell::PowerShell
            && !is_simple_enough_to_survive_powershells_dropped_quotes(relative_path));
    if needs_fallback {
        jj_command_line_for(shell, folder, &["resolve"])
    } else {
        jj_command_line_for(
            shell,
            folder,
            &["resolve", &format!("root-file:\"{relative_path}\"")],
        )
    }
}

#[cfg(test)]
mod tests;
