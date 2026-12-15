# RFC-081 handoff Amendment A4: the wording of `name_fix`

The owner changed Amendment A3 §3's pending text on 2026-12-15 ("Yes. Approved."). **It replaces
A3 §3's table; everything else in A3 stands.** **This amendment is immutable.**

| Key | English | Japanese |
|---|---|---|
| `plain.release.name_fix` | Fix the release name you entered. | 入力したリリース名を修正してください。 |

Why: 「上の」 named a position, which reads unnaturally and becomes false if the layout changes.
「入力した」 says which name, and pairs with the empty case's 「リリース名を入力してください。」.
"Fix" matches `fix_one` ("Fix 1 item before saving.").

If A3-3 is already committed with the old text, change it in a follow-up commit; never amend a
pushed commit. Run the jargon guard with the text in. Image 6 shows this text.
