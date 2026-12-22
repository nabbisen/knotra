# Amendment A2 to "Get latest opens with focus": one press is one press

**Amends:** `get-latest-opens-with-focus.md`, after Amendment A1. **Baseline:** `origin/main` at
`12b93c1` or later. **Start now.** This is a measurement. It commits nothing.

## The question

While A1's §3 was measured, one Enter on a row's checkbox toggled it twice. It came right after Space
had turned selection mode on. The evidence index also says the checkbox "does not answer Enter". Two
toggles leave the checkbox as it was, so both may be one event.

RFC-075: Enter or Space presses the focused control **once**. Is that true right after the page has
changed under the focus?

## 1. Measure the exact sequence

In one isolated session, 30 times each, counting toggles per press:
- Space on **Select**, then Enter on the checkbox that now has focus;
- Enter on **Select**, then Enter on the checkbox;
- Space on **Select**, then Space on the checkbox.

Leave selection mode between rounds. For each press record: the toggles counted, the key events the
window received (press, repeat, release), and the checkbox before and after. Vary the wait before the
second key: none, 50 ms, 500 ms.

## 2. Decide by what arrived

- **Every press toggled once:** say so, with the table. The question is closed.
- **Two toggles from two press events:** the script sent or repeated a key. Fix the script and measure
  again. The script is not part of the repository.
- **Two toggles from one press event:** a defect. **Stop and report,** with the sequence and the log.
  Do not fix it: the rule belongs to snora's control, and where to correct it is a design question.
- **No toggle from a press event:** a defect too. Stop and report.

## 3. Ground rules

- Any probe is added in a scratch worktree with its own target directory, never in the shared checkout.
- knotra runs only through the session script.
- Correct the sentence in the A1 evidence index about the checkbox and Enter, to match the result.

## 4. Report

The table, the event log of any press that was not exactly one toggle, and the corrected sentence.
