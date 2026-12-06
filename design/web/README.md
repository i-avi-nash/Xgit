# Xgit web interface prototype

Open `index.html` in a browser. No build, server, dependencies, Git operations, or network access are required. All repository content is sample data. The small **Prototype** label in the status bar identifies the mock UI.

## Screens

Use the sidebar, top tabs, toolbar, Review menu, or direct hash routes:

| Screen | Route |
|---|---|
| Workspace: history and commit details (default) | `#history` |
| Changes | `#changes` |
| All commits | `#commits` |
| Branches | `#branches` |
| Remotes | `#remotes` |
| Tags | `#tags` |
| Stashes | `#stashes` |
| Worktrees | `#worktrees` |
| Conflicts | `#conflicts` |
| Activity | `#activity` |
| Welcome / empty repository | `#welcome` |
| Settings | `#settings/appearance` and `#settings/general`, `/git`, `/accounts`, `/diff`, `/keyboard`, `/advanced` |

Settings are stored in browser localStorage. Stage, unstage, commit, branch, and remote controls only change local mock state. Refresh restores sample repository content; saved settings persist. `Ctrl+K` opens the command palette and `Esc` closes overlays. The Review menu links to every screen for sign-off.

Browser review captures are stored separately in `design/captures/`. They predate the final Workspace and Changes layout and should be refreshed before visual sign-off.
