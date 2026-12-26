# Amendment A2 to "Every Tab stop can be seen": the name takes the room that is left

**Amends:** `every-tab-stop-can-be-seen-amendment-a1-text-gives-way.md`. **Baseline:** Amendment A1's work, not yet
committed. **Start now.** Both amendments land together.

A1's §2 and §4, and the padding and the Theme line of §3, are right. Two things are left.

## 1. The workspace name

The name is cut after a fixed number of letters, chosen by the language of the interface. Measured:

| Window | Interface | Name | Shown | Settings button |
|---|---|---|---|---|
| 1280 × 720 | English | `customer-projects` | `customer…` | full size, about 700 px of the header empty |
| 1280 × 720 | Japanese | `customer-projects` | `custo…` | full size |
| 800 × 600, 150 % | English | 60 × `W`, two workspaces | `WWWWWWWW…` | **3 px wide** |
| 800 × 600, 150 % | English | `請求書発行システム一覧`, two workspaces | `請求書発行システ…` | **0 px wide** |
| 800 × 600, 150 % | Japanese | `請求書発行システム一覧`, two workspaces | `請求書発行…` | 34 px wide |

So an ordinary name is cut where there is room, and the defect of A1 §1 remains. The name's language is not the
interface's.

- **The name is shortened only when the header has no room for all of it.** It then takes exactly the room that the
  tabs, the status text, the three controls and the gaps leave.
- Cut by **measured width**, in the font it is drawn in, never by a count of letters. Cut between whole characters.
- The tooltip appears only when the name is cut.
- If even "…" has no room, stop and report the window and the language.

**Tests,** at 800 × 600 and 1280 × 720, zoom 100 % and 150 %, both languages, one workspace and two, and while
"Checking…" is shown:

- the names in the table, `Main`, 60 × `a`, and 60 × `あ`: every header control keeps its natural size;
- `customer-projects` and `請求書発行システム一覧` are shown in full at 1280 × 720, zoom 100 %.

The first test must fail on A1's code for 60 × `W` and for `請求書発行システム一覧`.

## 2. The welcome text in Japanese

The side padding leaves 752 px at 800 px, and the text's last line becomes 「す。」 alone. Proposed:

> 最初のプロジェクトフォルダーを追加してください。knotra が確認し、必要な対応を表示します。

It fits on one line there, with about 44 px to spare, and passes the guard's four cases. It also matches the English
better: "show what needs your attention".

**The text needs the owner's yes first,** recorded in this folder's `README.md`. Do §1 meanwhile. No exception in
the guard.

## 3. A comment

In `tab_stop_guard.rs` the comment says that a window's footer is checked like a page control. It is not: a footer
button lies below the body's top edge, so it counts as scrolling. Either check it, or say that
`dialog_footer_guard.rs` does.

## 4. Report

One commit or more for A1 and A2 together; A1's three before-and-after pairs, the header with a long name included
(A1's report had two pairs, both of the welcome screen); the number of stops walked; the CI run with the jobs that
ran, macOS included.
