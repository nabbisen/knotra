# RFC-081 handoff Amendment A3: the step first, and full width

Answers report 384 (Review 386). **Start now**, on `main` at `f1001e5` or later. **Three
commits** (§1–§3), one report. **This amendment is immutable.** The checkout and test-isolation
rules of the handoff hold: every git command in tests and fixtures runs with
`GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`. Never read the owner's own configuration
files.

**A change to this amendment's instructions is filed as a request. A coordinator does not decide
it.**

## 1. Commit A3-1: History draws the step right under the project (F1)

- **The order in `view/history.rs`,** for each project in an expanded entry:
  1. name and badge;
  2. skip, rolled back or rollback failed note;
  3. **the step:** its sentence, then each command with Copy;
  4. the commands run ("コマンド");
  5. the tool's message.
- **Test:** for an entry with two failed projects, each project's step sentence comes after its
  own name and before the next project's name, and before its own commands run. Both languages.

## 2. Commit A3-2: the release window's step spans the row (F2)

- **Under a project's row** in Save release point's result, the step's sentence and its commands
  (with Copy) take the row's full width below the name, as Get latest's result does. They are not
  confined to the result column.
- **Test:** at 800 × 600 and 150 %, Japanese, the longest step (`release_point_not_removed`) is
  laid out at the row's full width. Extend the existing overflow guard for this window.

## 3. Commit A3-3: the button says why, truly (F3)

- **The disabled "Run the ready check":**
  - name empty → `plain.release.name_required` (unchanged);
  - name entered but broken → **`plain.release.name_fix`**.
- **The new text,** both catalogs, character for character. **Pending the owner's approval:** if
  the owner changes it, I issue an amendment.

| Key | English | Japanese |
|---|---|---|
| `plain.release.name_fix` | Correct the release name above. | 上のリリース名を修正してください。 |

- **First,** run the jargon guard with the text added.
- **Test:** in both languages, with `v1..2` the field shows `name_double_dot` and the button's
  reason is `name_fix`; with an empty name, the reason is `name_required`. `name_required` is never
  shown while the field holds text.
- **Guide:** check `docs/src/guide/save_release_point.md` for wording this makes false.

## 4. Evidence

Retake, live through `gui-session.sh`, with the same privacy and chunk checks:

- **Image 4:** Save release point after a failed undo, Japanese, 800 × 600, 150 %, details closed.
  It must show a step at full width.
- **Image 5:** History, the same run, Japanese, both failed projects' steps in one frame. Scroll so
  both are in view, or take two frames, and say which.
- **Image 6:** both languages, `v1..2`, showing the button's reason `name_fix`.

**Then remove the fixtures:**
- delete `.git-exclude/tmp/rfc081-evidence/` and the `/tmp/knotra-rfc081-evidence` symlink;
- restore any mode you changed first (`chmod -R u+w`).
- Paste `ls` of both afterwards.

## 5. Report

Number it one above the highest in `.git-exclude/review-request/`.

- Per commit: the test failing at `f1001e5`, then passing.
- The images, with the index and the privacy check.
- Gates, pasted, with each crate's counts and their sum (902 at `f1001e5`).
- **CI's result once its run has finished, with the id.**
- knotra's status, reflog (pasted) and `git worktree list`.
- **Anything instructed and not done, said as such.**
