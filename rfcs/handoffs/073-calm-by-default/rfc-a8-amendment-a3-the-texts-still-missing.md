# Amendment A3 to the RFC-073 A8 handoff: the texts still missing

To: `rfcs/handoffs/073-calm-by-default/rfc-a8-one-name-for-each-thing.md` and its Amendments A1 and
A2. Follows Review 372 of your report 240. Issued 2026-12-12. **Immutable.**

**Start now.** Baseline: `origin/main` (`5fb8bf2` or later). Your pushed commits stand. This adds two
commits, a smaller set of evidence, and one report.

## 1. First commit: texts

| Key or place | Now | Becomes | From |
|---|---|---|---|
| `plain.release.fix_one` (ja) | 保存前に1件修正してください。 | 保存前に 1 件修正してください。 | handoff §1, W9 |
| `plain.activity.retry_context_again` (ja) | 作業エリアの変更をもう一度開いてください。 | 「作業エリアを変更」をもう一度開いてください。 | handoff §1, W8 |
| `plain.disabled.no_upstream` (en) | No shared source is set for these projects. | No shared source is set. | D20 |
| `history.status_success`, and its `label_en` in `history.rs` | Success / 成功 | Done / 完了 | D19, "a whole run's result" |
| `plain.activity.skipped_count` (ja) | {n} 件対象外 | {n} 件スキップ | D19 |
| `plain.activity.skipped`, the plan's row in `smart_pull.rs` | skipped / 対象外 | Skipped / スキップ: use `plain.get_latest.skipped_row`, and remove this key if nothing else reads it | D19 |
| `plain.get_latest.note_needs_choice` (en) | Needs your choice — skipped until resolved. | Needs a choice — skipped until resolved. | D20 |
| `selection_bar.rs`, the selected count | `"✓  {}  {}"`: two spaces on each side of the number | one space: "✓ 2 selected" / 「✓ 2 件選択中」 | handoff §1, W9 |

- 「対象外」 **stays** in `plain.selection.hidden_suffix`. There it means "not included", which is the
  owner's own wording, and not an operation's result.
- **The W9 test was never written.** Reject any Japanese catalog value with a digit or `}` directly
  before 件, and check the joined `selected_suffix` and `hidden_suffix` texts. Show it failing
  first.
- **A D19 test:** the Japanese result words, in every place that shows one, are only 完了, 失敗,
  スキップ, 一部失敗, ロールバック済み and ロールバック失敗.
- **Guide:** `settings.md:17` "operation log size" → "history size"; `get_latest_safely.md:11`
  "needs your choice" → "needs a choice".
- **Comments** that name things that are gone: `note_unsaved` (`i18n.rs:2302`), `StatusUnknown`
  (`keyboard_acceptance.rs`, seven places), "Partial" (`history.rs:693`).

**§0's table is still owed.** Neither 237 nor 240 pastes it. Make it now, against the current
catalogs: every hit of the handoff's §0 words and A1's two, each with "changed" or the reason it
stays. It would have found most of the rows above.

## 2. Second commit: the glossary (D22)

D22 says the table "holds every name in D19 and D20". These are missing:

- D19: Needs help, In progress, Done, Failed, Some failed;
- D20: History, History size, Shared source, "No shared source is set.", the list (一覧), Resolve,
  Stop resolving.

**The test must not skip a row silently.** Today a row of the first table that does not parse is
passed over.
- Every row of that table must parse, or the test fails.
- A name with no catalog key of its own ("the list") has `—` in the key column. The test allows `—`
  only for that name.
- A trailing ":" in the catalog ("Shared source:") is ignored in the comparison.

## 3. Typing across the mode change

The captures in `a2-crossing/` do not cross. The strip says "Get latest: 1 done", which is shorter
than a failed result, and in `b-typed-mob.png` the list still has its own scrollbar, below the
toolbar. **Replace them with a test,** which is stronger than a capture:

- in `keyboard_acceptance.rs`, with `Rig` (its widget state lives across redraws), in A2 §3b's scene
  at 800 × 600;
- focus Search; type `m`, `o`, `b`; then press Backspace three times;
- at every step, assert the field's text, that Search still has the focus, and the mode (off when
  empty, on otherwise).

If focus is lost at the change, that is a real defect: stop and report. If `Rig` cannot type into a
field, capture it live instead, with a failed result on the strip.

## 4. Evidence

**After captures only.** I drop the remaining "before" captures: the catalog diff shows the old
texts. Settings A and B, both, on the final commit:

1. **The Loading group.** It is missing from both settings, and 240 does not say so. If the live
   window passes it too fast, use a headless capture through `app::update`, before any status
   arrives.
2. **Get latest's summary and the strip, with done, failed and skipped.** This is reachable live. The
   `default` scene's toolbar **Get latest safely** gave "6 succeeded, 1 failed, 13 skipped" in Tasks
   138 and 144 (`evidence/task-138/index.md` line 131, `evidence/task-144/index.md` line 39).
3. **History,** with that run ("Some failed") and a run that is all done ("Done").
4. **Change work area, for a project with uncommitted changes.** `14-change-work-area-blocked.png`
   shows the resolving text, not this one.
5. **Setting B only:** the ready check with both "Ready to finish" and "Uncommitted changes".

**Correct `INDEX.md`**, so that each line says what its image shows:
- `01-dashboard-startup` shows no Loading group;
- `11-dashboard-chip-changed-files.png` is the same file as `01`, byte for byte;
- `setting-b-after/09` shows one blocker, not two;
- `a2-crossing/*` show "1 done", and no crossing.

Open each image and read it before writing its line.

## 5. Report

One report that replaces 240. Write each statement from the committed code or the image, not from
an earlier report. Review 372 §3 lists the statements in 240 that are not true. Include §0's table,
each new test failing and then passing, every gate, and CI's result.
