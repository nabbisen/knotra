# RFC-074 handoff — Amendment A2: the plan says which projects have updates

RFC: `rfcs/accepted/074-one-step-not-three.md`, Amendment A2 (D7). Read it first.

**Start now.** Baseline: `origin/main`. One stage, one review request. No version change, no
release preparation. It touches only the plan (`knotra-app`) and the catalog. It can run before or
after RFC-076 stage 1, which touches only `knotra-vcs`.

**This handoff is immutable.**

## 1. One fact, taken when the plan is built

- A project **has updates known** when its status at plan time shows `remote.behind > 0`.
- **Record it when the plan is built** (`SyncState::build_plan` / `set_selection`, `state/sync.rs`),
  as a set of project ids in `SyncState`. The rows, the summary line and every test read that one
  set, through **one function**.
  - **Why at build time:** a background refresh during planning must not make the rows and the
    count disagree, or change a row's words under the user.
  - **Why in `knotra-app`:** adding a public field to `knotra-vcs`'s `SmartPullPlanEntry` would
    break struct literals in that published crate's users. Keep `knotra-vcs` unchanged.

## 2. What the plan says

- A row whose disposition is `Pull`:
  - updates known → "Get latest" (`plain.get_latest.action_get`), as today;
  - none known → the new text, "Check, then get anything new".
- `StashAndPull` ("Get latest anyway", the user's own choice) is unchanged, and stays in the "Get
  latest" count.
- **The summary line** (`plan_summary_segments`, `view/overlays/smart_pull.rs:742`) gains the new
  count, in this order: "Get latest", "Check, then get anything new", "Only check for updates",
  "Skip". A zero count is left out, as today. The counts must sum to the rows.
- **"Start getting latest" stays available** when only "Check, then get anything new" rows (with or
  without "Only check for updates" and "Skip") remain. Check what decides its availability
  (`SmartPullPlan::is_noop` and its callers) and report it. A plan of only such rows is **not**
  "nothing would change".
- The row's own "Get latest safely" button (RFC-074 D3) keeps its condition.
- **Executing does not change:** the same disposition, the same run.

## 3. The text

A new key, both catalogs, exactly as the owner accepted:

- English: "Check, then get anything new"
- Japanese: 「確認して、新しいものがあれば取得」

Add it to the label guard if it can be squeezed, and check it never wraps inside a word in the
summary line (that line's existing guard).

## 4. The guide

`docs/src/guide/get_latest_safely.md` describes the plan's counts ("how many projects will get the
latest, how many will only check for updates, and how many are skipped"). Correct it to name the
new count, with each sentence checked against the code. Each bold UI name stays on one line.
`mdbook build docs` must succeed.

## 5. CHANGELOG

In `[Unreleased]`, exactly:

```markdown
### Changed — Get latest safely's plan says which projects have updates

The plan now shows projects with updates known apart from those with none known yet. Those with
none known read "Check, then get anything new": they are checked first, and get anything new. The
count above the list counts them apart, so it no longer suggests that every project will change.
```

## 6. Tests and captures

Through the real message path:

| Case | Expect |
|---|---|
| The demo's mix: one project behind, three clean with upstream and none behind, one dirty, one conflicted | rows: one "Get latest", three "Check, then get anything new"; line: "Get latest: 1 · Check, then get anything new: 3 · Only check for updates: 1 · Skip: 1" |
| The same in Japanese | the same counts, with the accepted Japanese text |
| A background refresh while planning changes one project's `behind` | rows and count unchanged until the plan is rebuilt |
| Only "Check, then get anything new" rows | "Start getting latest" available |
| A dirty project set to "Get anyway" | "Get latest anyway"; counted in "Get latest" |
| Opened from a row's own button (D3) | that one project, "Get latest: 1" |

**Captures,** by the owner's GUI rules, `--scene demo`, the same script before (`origin/main`) and
after, every XDG folder isolated, every path, name and time read, the PNG chunks audited:

| # | Question | Worst case |
|---|---|---|
| C1 | Does the plan no longer suggest that four projects will change? | Japanese, 150 %, Light: the plan opened from the toolbar with nothing selected |

## 7. Report

- §1's function and where the set is filled.
- §2's availability finding.
- The tests; the capture pair, with its privacy inspection.
- §4's corrected sentences.
- Gates on `+1.95`, with each crate's counts and their sum, **pasted**, and `mdbook build docs`.
- **CI's result once the run has finished, with its run id.**
- knotra's status, reflog (pasted) and `git worktree list`.
