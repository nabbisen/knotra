# RFC-086 implementation handoff

**RFC:** RFC-086. Read it first. **Two commits, then one review request.** Commit messages name
"RFC-086". RFC-083 D1 applies: file as soon as the work is pushed, with the run ids.

**Ground rules:**
- Never change a tracked file in the shared checkout to get a baseline. Use a scratch worktree at the
  baseline commit, with its own `CARGO_TARGET_DIR` outside that worktree.
- The knotra binary runs only through `gui-session.sh`, with any arguments, for any reason.
- Run `record_reference_guard` before pushing.

## 1. Commit 1: the version (D1)

- `Cargo.toml`: `snora = { version = "0.72", … }`, features unchanged. Then `cargo update -p snora`.
- Paste the lockfile's changed packages, each with its reason.
- **If any source file needs a change to compile, stop and report it.** None is expected.
- `cargo deny check` stays clean.

## 2. Commit 2: the plan's rows are named by project (D2)

- `ids::smart_pull::check_only` and `get_anyway` take a `&ProjectId`, as `ids::row` does.
- Change every caller: the entry id, the two rows' controls, and the window's `reserved` list.
- **Test, failing first in a scratch worktree:** a plan is shown, a retry brings a plan whose
  projects differ or are in another order, and a name still means the same project.
- Update the comments that say these names use the row's index.

## 3. Focus while rows change (D3)

A debug build, live, by keyboard. In each case note the focused control before and after:
- **Dashboard:** focus a control in a row, then let a status change re-sort the list.
- **Get latest window:** focus a control while results arrive.
- **History:** focus a control in an entry, then let a finished operation add an entry above it.

Paste each session's whole stderr log. If a case cannot be reached by a user, say why, and show it
through `app::update` instead. If focus moves or a warning appears, stop and report it.

## 4. Nothing visible changes (D4)

- Pictures before and after, by the same script, in English and Japanese, at 1280 × 720 at 100 % and
  800 × 600 at 150 %: Dashboard, selection mode, History, Settings, and the Get latest plan.
- State the comparison method, and every difference found, including none.
- The usual privacy check: the strict chunk check by a script, then every path, name and time shown.

## 5. Report

- §1's lockfile changes, §2's test failing then passing, §3's logs, §4's comparison;
- the tests changed, counted from the diff;
- CI's run ids.
