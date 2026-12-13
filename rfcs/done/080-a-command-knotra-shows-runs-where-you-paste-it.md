# RFC-080 - A command knotra shows runs where you paste it

| Field | Value |
|---|---|
| Status | Implemented (main: 0d134a9, f43b5d4, cb2ba3b..1ee8aa3), with handoff Amendment A1 (94d8d73, a5f43e0) |
| Decided by | project owner, 2026-12-12 - D1, D2 and D3 accepted as proposed |
| Priority | High - on Windows, every recovery command knotra shows fails when pasted, and none can be copied |
| Effort | Small - one function in `knotra-vcs` used at eight places and by the finishing command, one Copy control in three places, tests |
| Target | 0.38.0 |
| Related files | `crates/knotra-vcs/src/vcs/git.rs:1015`, `:1057`, `:1130`, `:1186`; `crates/knotra-vcs/src/vcs/jj.rs:489`, `:502`, `:549`; `crates/knotra-vcs/src/vcs/adapter.rs:434-443`; `crates/knotra-vcs/src/model/conflict.rs:68` (`finish_command`); `crates/knotra-app/src/view/overlays/freezer.rs:459`, `view/overlays/context_switch.rs:348`, `view/history.rs:609` |
| Related RFCs | RFC-045 D3 (a copied command quotes what it did not write), RFC-077 D2 (the finishing command and its Copy), RFC-073 A8 (a result says what happened) |

## Problem

When an operation fails, knotra shows the commands that put things right. They are built as
`cd {path:?} && <command>`. Measured with Rust 1.95:

```
cd "C:\\Users\\me\\My Projects\\svc" && git fetch --prune
cd "/home/me/a$(id)b" && git fetch --prune
```

- **P1. On Windows the command does not run.**
  - Windows PowerShell 5.1, the one Windows starts by default, rejects `&&`: "The token '&&' is
    not a valid statement separator in this version."
  - `{:?}` doubles every backslash in the path.
  - In `cmd.exe`, `cd` to another drive does not change the drive.
- **P2. A name is pasted as code.**
  - `{:?}` is Rust's debug form, not a shell's quoting. Inside `"…"`, a shell still runs
    `$(…)` and backticks, and PowerShell expands `$name`.
  - Branch and release-point names are not quoted at all (`git switch {target}`,
    `git tag -d {name}`, `jj edit {target}`). Git allows `;`, `$`, `(`, `)` and `'` in a branch
    name, and a branch can come from a repository the user cloned.
  - RFC-045 D3 set the rule: a command offered for copying quotes what knotra did not write, or
    is not offered for copying.
- **P3. The command cannot be copied.** knotra's text cannot be selected, so the user must type
  the folder path by hand. RFC-077's finishing command has a Copy; these do not.
- **P4. RFC-077's finishing command has no folder.** `git rebase --continue` runs only from
  inside the project, and nothing on screen says which folder that is.

## Design

### D1. One command, no `cd`, no `&&`

Every command names its folder with the tool's own option:

- Git: `git -C <folder> <arguments>`;
- Jujutsu: `jj -R <folder> <arguments>`.

So each command is one program with its arguments. It runs the same in PowerShell, `cmd.exe`,
bash, zsh and fish, from any folder. The jj conflict hint keeps its two commands, each on its own
line. RFC-077's finishing command becomes `git -C <folder> rebase --continue` (and the same for
the other four operations); its sentence, "To finish, run this in your Git tool:", is unchanged.

### D2. Every argument knotra did not write is quoted for the user's shell

One function in `knotra-vcs` builds every command line from a program and its arguments. Each
argument is left as it is when it holds only ASCII letters, digits and `-_./:@%+=,` (and `\` on
Windows). Otherwise it is quoted:

- **Windows:** single quotes, with each `'` written twice (PowerShell's literal string);
- **macOS and Linux:** single quotes, with each `'` written as `'\''` (POSIX).

Single quotes are literal in both shells, so nothing inside them runs. No other form is built
anywhere; a guard test finds any `format!` that builds a command another way.

**What stays as it is:** command lines already saved in History keep their old form. They are
knotra's own record of what it said at the time.

### D3. Each command has a Copy

Beside each command, in the release window's result, Change work area's result and History's
detail, a **Copy** puts that one command on the clipboard. It is RFC-077's control: the same
look, the same texts, a Tab stop.

| Key | English | Japanese |
|---|---|---|
| `plain.resolve.copy_command` (existing) | Copy | コピー |
| `plain.resolve.copied` (existing) | Copied. | コピーしました。 |

No new texts.

## Tests

- **D2:** for each platform's rule, the folder and name cases `a b`, `it's`, `x;rm -rf ~`,
  `a$(id)b`, `` a`id`b ``, `$HOME`, a Japanese name, and a Windows path with spaces. Each must
  come back unchanged from a real shell: `sh -c 'printf %s "$1"'` on Unix, and PowerShell on the
  Windows CI runner.
- **D1:** each of the nine commands (eight places; the jj conflict hint has two) and the finishing command, built for a folder with a space, contains no `cd` and no
  `&&`, and starts with `git -C` or `jj -R`. A run of the Git command against a real repository
  succeeds from an unrelated working folder.
- **D3:** Copy writes exactly the command shown, in all three places, in both languages; the
  keyboard reaches it.
- **The guard:** a `cd ` or ` && ` in a `knotra-vcs` command string fails the build's tests.

## Out of scope

- `cmd.exe` users: D1 runs there, but a quoted argument (a folder with a space) does not, since
  `cmd.exe` has no single quotes. PowerShell is Windows' default.
- The English "situation" lines in `RecoveryHint`; the whole-app review will look at them.

## Decision needed

1. D1 and D2, as above.
2. D3, the Copy beside each command (recommended: without it the user retypes a folder path).

The handoff goes out on acceptance. It does not change any text in the catalogs.

**Accepted by the owner on 2026-12-12** ("Yes. Accepted."): D1, D2 and D3, as proposed. The
handoff is `rfcs/handoffs/080-a-command-knotra-shows-runs-where-you-paste-it/implementation-handoff.md`.

**Implemented** in `0d134a9` (D1, D2) and `f43b5d4` (D3), with fixes to the Windows test in
`cb2ba3b`..`1ee8aa3`, and handoff Amendment A1 (`94d8d73`, `a5f43e0`: quote what a shell reads as
syntax). Reviews 378 and 379.
