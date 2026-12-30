# Save release point

Creates a tag (Git) or bookmark (jj) in every selected project, or in none of them.

Select projects and click **Save release point** on the selection bar, or press
`Ctrl+T`. Opens a modal over the Dashboard.

**Workflow**: enter a release name (letters, numbers, dots, dashes, or underscores; it can't
start with a dot or a dash, end with a dot or `.lock`, or contain two dots in a row — the field
names the exact rule a name breaks as you type) → select projects → run the ready check (looks
for uncommitted changes, a project still in a conflict — a choice needed, or ready to finish — a
name already in use, or a project that could not be read) → confirm (blocked if any included
project has a blocker) → save (one project at a time, undoing it from every project that
already had it if one fails) → result.

Never overwrites an existing tag automatically — delete it first if intentional.

## If saving fails

knotra stops at the first project that fails, and removes the release point from the projects
that already had it. Each project says what happened to it.

| Result | Meaning |
|---|---|
| **Done** | The release point was saved. |
| **Failed** | It could not be saved. Its own step is shown directly under it: what happened, and what to do. |
| **Undone** | It was saved, then removed. Nothing is left to do. |
| **Undo failed** | It was saved, and could not be removed. Copy the command shown under the project, and run it in a terminal. |

## If a project is not ready

knotra saves nothing until every selected project is ready. Each project that is not says why.

| The message starts with | What to do |
|---|---|
| **Needs a choice** | Open **Resolve** on the project's dashboard row and settle each file. |
| **Ready to finish** | Open **Resolve** on the project's dashboard row, copy the command it shows, and run it in your Git tool. |
| **Uncommitted changes** | Commit the changes. |
| **This release name is already in use** | Choose another name, or remove the old release point. |
| **Couldn't read this project** | Make sure the project's folder still exists. |

Then run the ready check again.
