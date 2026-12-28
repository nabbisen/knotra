# Amendment A3 to "An open list can be used": the tests can fail

**Amends:** `an-open-list-can-be-used-amendment-a2-a-click-stays-in-the-list.md` §3. **Baseline:** `origin/main` at
`a927ca5` or later. **Start now;** tests only, and it may share a push with other work.

The fix is right and stays. A grid of clicks over the whole card, all ten lists, at 1100 × 900 and 1280 × 720:
86 clicks reached another control without the fix, none with it.

## 1. What the tests miss

- **The click test tries two points beside each short item, and catches one list.** The grid shows that three leaked:

  | List | What a click on its empty part pressed |
  |---|---|
  | Theme, in Settings | Zoom, Refresh automatically |
  | Log size | Simultaneous reads, the Advanced heading |
  | Simultaneous reads | the Advanced heading |

  Group and Sort leak only with a section under them, and the test's page has none.
- **The wheel test cannot fail.** It looks for a message, and scrolling the page sends none. It passed without the fix.

## 2. What to do

- Click a grid, about 6 px apart, over the whole card. Allow only that list's own messages. Give Group and Sort a
  dashboard with the "All set" section under the open list.
- The wheel test reads the page's scroll position before and after, on a page long enough to scroll. First show, in
  the same test, that the wheel moves the page when no list is open.
- Without the wrapper, the click test fails for Theme, Log size, Simultaneous reads, Group and Sort, and the wheel
  test fails. **Name each in the report.** If one does not fail, say so and why.

## 3. Report

The failures without the wrapper, by list; everything passing with it; the CI run with the jobs that ran.
