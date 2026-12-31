# RFC-090 — implementation handoff, Amendment A1: tests that can fail

Amends [`implementation-handoff.md`](implementation-handoff.md). Issued 2026-12-31. **Immutable.**

**Start now,** from `origin/main`. Two commits, one report: the adapter and its tests (§1 to §5), and the
drawn-window test (§6). No new text on any screen.

CI, the shared skip rule, both adapter fixes and the command with Copy are right as shipped. As before,
never install or run `jj` on the owner's computer: use a branch, `rfc-090-a1`, and `workflow_dispatch`.
Proofs that must fail stay on the branch and do not come to `main`.

## 1. No test skips by its own rule

`resolve_file_command_actually_resolves_the_named_file_through_a_real_shell` checks for `jj` itself and
returns. In a CI run without `jj` it counted as passed. Move it to the integration tests
(`jj_resolve_file_command` is public) and use `require_jj_or_skip`. Then search all crates for any other
Jujutsu test with its own check.

Proof: a branch run without `jj`, in which **every** test that needs `jj` fails.

## 2. The command that resolves a file

- **Every system:** a path with `"` or `\` uses the fallback `jj -R <folder> resolve`.
- **Windows:** `jj` prints `src\lib.rs` there. First turn `\` into `/`, then apply the rule for simple
  names. A Windows file name cannot contain `\`, so nothing is lost.
- Build it from a function that takes the `Shell`, as `command_line` does, so both forms are tested on every
  system, by the exact string. Remove `|| built.contains("root-file:")`: with it, the check accepts any path.
- **"Only that file":** the test's repository gets two conflicted files. After the command, the named one is
  resolved and the other is not. For the fallback, both are.

## 3. Reading `jj` does not depend on the user's colours

With `ui.color = "always"` in the user's settings, `jj` colours what knotra reads, so `true` is no longer
`true`. The user would then always read that the conflict state is unknown, and before this RFC a conflict
was read as none.

- Every `jj` command whose output knotra **parses** gets `--color never`, from one shared helper: the
  conflict check, the conflicted files, both histories, and the bookmark names.
- In CI, the Linux job sets `JJ_CONFIG` to a small file with `ui.color = "always"`. The adapter then runs
  against an awkward setting in every test. The tests' own `jj` calls already use their own configuration.
- Show the tests failing with that file before the helper is used.
- On a developer's computer the adapter still sees the developer's settings. Say so once, beside
  `require_jj_or_skip`.
- `CHANGELOG.md`, a new entry:

```
### Fixed — knotra reads Jujutsu correctly when its colours are always on

With `ui.color = "always"` in Jujutsu's settings, knotra could miss a conflict. Your colour setting no
longer matters to knotra.
```

If a test shows that this was not so, stop and report.

## 4. The failed conflict check has its test

Take the decision out of `detect_jj_conflict` into a function of two values: did the run succeed, and what
did it print. Test it without `jj`: success with `true`, `false`, nothing, and anything else; failure with
nothing, and failure with `false`. Remove the comment that says it cannot be tested.

In the changelog entry for this fix, "knotra could say a file had no conflict" becomes "knotra could say a
project had no conflict": the check is for the project.

## 5. Each row of the table, with a test that can fail

For each: if the function did nothing, the test must fail. Compare with what `jj` says.

| Row | What is missing |
|---|---|
| Status | `read_project_status` of a clean project, one with a changed file, and one with a conflict |
| Change the work area, by change | The target is an older change with other content; `jj` then names it as `@` |
| Get latest | The remote has a commit the clone does not have; after `fetch`, and after `smart_pull`, `jj` finds it |
| Ready check | A project with a conflict is refused for that reason |
| Commands for copying | Each caller of `jj_command_line`: Get latest failed, its two commands after a conflict, the change of work area, and removing a release point. Run from another folder, and check the **effect**. Any exit code passes today, also "command not found". For Get latest failed: add the remote afterwards, run the shown command, and the commit arrives |

`smart_pull` with a conflict after fetching needs a repository that already has one.

## 6. Left from RFC-089's handoff Amendment A1

Its §1 asked for a test and has none: in a drawn window, the reason and the name have the same left edge, in
Change work area's list and in the workspace menu, at 100 % and 150 %. The pictures are right today; the
test keeps them so. See it fail once with the padding removed.

## 7. Report

- The table of the first handoff's §2 and this one's §5, with the test's name in each row.
- The runs: without `jj`; with colours on, before the helper; the last one on `main`.
- Everything the tests found, also what you did not fix.
- The checkout rules of the first handoff stay. Messages cite "RFC-090". No AI attribution.
