# Dashboard

The Dashboard is knotra's home screen — every registered repository as a row.

## Row anatomy

Each row shows: project name, VCS badge (Git / jj), current work area
(branch or change-id), status indicator, and Local commits / Updates
available / Unsaved files / New files counts.

## Status indicators

Rows are grouped into three tiers by how much attention they need:
**Needs help** (action required), **In progress** (work or changes waiting),
and **All set** (nothing to do). The Needs help tier is shown first; All set
is collapsed by default.

Each status indicator uses both colour and text (WCAG AA compliant). The
chips at the top of the Dashboard are plain-language: **Needs help** /
**Unsaved work** / **Updates available** / **Local commits** / **All set**.
A project that needs help says why — commonly "A resolution choice is
needed" or "Project folder is missing" — in its own row and in the detail
panel.

## Filter chips, search, and grouping

Click status chips to filter rows. Use the search box to filter by project name. Projects with a `group` field are separated by header rows (alphabetically; ungrouped last).

## Selecting projects

Click **Select** in the toolbar, or a row's own checkbox, to choose a subset of projects for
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
