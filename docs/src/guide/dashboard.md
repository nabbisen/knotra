# Dashboard

The Dashboard is knotra's home screen — every registered repository as a row.

## Adding projects

**Add project folder** — in the empty-state screen or the Command palette — is the one command
for both adding a single repository and adding a whole folder of them.

Choose a folder. If it is itself a Git or jj repository, you name it and it's added. If it
isn't, knotra looks inside it and lists every project it finds — nothing is added before you
choose: untick any you don't want, then add the rest at once. A project already in the workspace
is marked **Already added** rather than added again.

The search never looks inside a project it already found (so one project folder living inside
another is never listed twice), never follows a symlink or a Windows junction, and lists but
never enters a hidden folder (one whose own name starts with `.`). A hidden project — `~/.dotfiles`,
say — is still added normally if you choose its folder directly; the search only skips entering
*other* folders' hidden children on the way past them.

A folder already in the workspace is never added a second time, by either path to it.

Adding one project or a whole folder's worth this way can be undone with the activity strip's own
**Undo**, as long as nothing else has changed since.

## Row anatomy

Each row shows: project name, VCS badge (Git / jj), current work area
(branch or change-id), status indicator, and Local commits / Updates
available / Changed files / New files counts.

## Status indicators

Rows are grouped into tiers by how much attention they need: **Loading**
(status not read yet — shown only while any project is still loading),
**Needs help** (action required), **In progress** (work or changes
waiting), and **All set** (nothing to do). Loading, when shown, comes
first, followed by Needs help; All set is collapsed by default.

Each status indicator uses both colour and text (WCAG AA compliant). The
chips at the top of the Dashboard are plain-language: **Needs help** /
**Uncommitted changes** / **Updates available** / **Local commits** / **All set**.
A project that needs help says why — commonly "Needs a choice",
"Ready to finish", or "Project folder is missing" — in its own row
and in the detail panel. See [Resolve conflicts](resolve_conflicts.md) for
the first two.

## Filter chips, search, and grouping

Click status chips to filter rows. Use the search box to filter by project name. Projects with a `group` field are separated by header rows (alphabetically; ungrouped last).

## Selecting projects

Click **Select** in the toolbar, then tick each project, to choose a subset of projects for
**Check for updates**, **Get latest safely**, **Save release point**, or **Change work area**. The
selection bar at the bottom of the Dashboard shows how many are selected and offers those actions.

A selected project stays selected until you clear its checkbox, click **Exit selection**, or press
`Esc` on the Dashboard with nothing else open — Escape does not clear it from History or Settings,
since the selection bar is shown only on the Dashboard. Filtering, searching, grouping, collapsing
a tier, and a refresh never clear a selection on their own. If a selected project is hidden — by
the current filter, search, or a collapsed tier — the bar says how many selected projects are not
shown; the actions above use only the ones you can see.

**Get latest safely** does not require a selection — see
[Get latest safely](get_latest_safely.md).

## Keyboard shortcuts

- Move focus: `Tab` / `Shift+Tab` (wraps) · activate: `Enter` or `Space` · close or clear: `Esc`
- Between projects: `↑` / `↓` / `j` / `k`
- `Ctrl+R` refresh · `Ctrl+K` change work area · `Ctrl+T` save release point · `/` or `Ctrl+/` search

Every control on the Dashboard is reachable by `Tab` — see
[Keyboard Shortcuts](../reference/keyboard.md) for the full list.
