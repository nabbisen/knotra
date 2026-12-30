# Change work area

Switch working branch (Git) or change-set (jj) across projects.

Select projects and click **Change work area** on the selection bar, or press
`Ctrl+K`. Opens a modal over the Dashboard.

**Workflow**: select projects → browse candidates (search-filtered; the current one is marked
and cannot be chosen again) → click a target → confirm (states what will change; a caution is
added if the project has uncommitted changes) → result with commands executed and a recovery
hint on failure.

**VCS note**: Git uses `git switch`; jj uses `jj edit`. The UI presents both as
"change work area".
