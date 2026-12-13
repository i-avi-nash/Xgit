# Approved UI handoff

Saved: 2026-12-06; updated 2026-12-13 (Asia/Calcutta). Native UI development is
paused at the user's request. Resume from the pushed checkpoints below.

## Approved design

- The commit graph has four approved styles in `design/web/focus-options.html`:
  **Original** (default), **Ribbon**, **Signal**, and **Halo**. Original uses a
  restrained ancestry spotlight: thin branch-colored lanes and nodes, with
  unrelated history dimmed on selection. Implement Original in the native UI now.
  Add the other three as selectable graph styles in Settings at the final UI
  development phase; their previews remain the design reference until then.

- The compact graphite Xgit source-control prototype in `design/web/` is the visual source of truth. Button option A is approved: flat fill, thin border, restrained corners, muted sage primary action.
- Workspace is for the commit graph and selected commit inspection. Its lower pane has Commit, Changes, and File tree tabs. The working tree and commit composer belong on Changes, not Workspace.
- Changes follows Fork's Windows pane structure: Unstaged above Staged in a vertically split left file pane; diff to the right; commit summary, description, Amend, and Commit below the diff on the right. No redundant Changes title row or radio-like glyph on Commit.
- Navigation, selected rows, and menu hover use the graph's inset translucent blur treatment. Settings and the other prototype routes use the same outer shell.

## Current files and review

- `design/web/index.html`, `styles.css`, and `app.js` run as a standalone, sample-data browser prototype. Start with `python -m http.server 4173 --bind 127.0.0.1 --directory design/web` from the repository root; open `http://127.0.0.1:4173/#history` or `#changes`.
- `design/web/README.md` lists the remaining routes. `design/captures/` contains earlier route captures and is **stale for the latest Workspace and Changes refinements**. Refresh captures before using them as sign-off evidence.
- The latest Workspace and Changes layouts, tabs, staging mock, and Commit label were inspected in the integrated browser. `node --check design/web/app.js` passed. These are prototype checks only.
- The prototype simulates Git; it does not inspect or mutate a real repository. Some secondary controls remain illustrative.

## Native UI progress at pause

- `crates/xgit/src/bin/shell.rs` now contains a native GPUI workbench rather than the
  original empty shell. It uses real local repository status/history and read-only
  reference listings, plus explicit unavailable states for Git mutations and remote
  actions that belong to later phases.
- Implemented surfaces include Workspace with history graph and commit detail tabs,
  All commits, Fork-style Changes layout, local branches, remotes, tags, stashes,
  Worktrees, Conflicts, Activity, Settings, and a no-repository Welcome screen.
  The user-approved compact graphite palette, bordered flat buttons, sage selection,
  and inset translucent selection/hover styling remain the visual target.
- Worktrees now show branch/detached/bare state, abbreviated HEAD, locked and
  prunable markers, and truncate long paths/hashes. The parser rejects malformed
  lock/prune markers.
- Welcome's Open repository button opens the existing folder picker. Clone/Create
  remain clearly marked as later work. The user asked to defer Welcome-screen work;
  do not change its startup behavior in the next UI pass.
- Activity now shows successful repository opens and refreshes in a compact,
  scrollable Recent operations card with relative times and a session-only Clear
  action. It does not invent fetch, commit, or push events. This screen was rebuilt,
  reloaded, and visually inspected on Windows.
- Settings persists theme and density. Version 4 of the local settings format now
  also stores UI font family/size, diff font family/size, and Show whitespace, with
  migration defaults. The Appearance controls and rendering behavior for these
  preferences are still pending; finish those before treating typography settings
  as a completed UI feature. Defaults match the prototype's Segoe UI 13, Cascadia
  Mono 12, and visible whitespace markers.
- Conflicts displays unresolved files beside a stage-preview placeholder; resolution
  remains unavailable.
- Windows GUI reload reviews were performed for Welcome, Settings, Activity,
  Worktrees, and a populated Conflicts view backed by a disposable local repository.
  The Open repository picker was opened and canceled. No screenshot artifacts were
  added, so these are implementation checks, not phase evidence or visual sign-off.
- Verification after Activity: `cargo fmt --all -- --check`,
  `cargo check --locked --features shell --bin xgit-shell`, and
  `cargo test --locked -p xgit --features shell -- --test-threads=1` passed on
  Windows (30 library passed / 1 ignored, 1 IME feasibility passed, 29 shell tests
  passed). After adding typography settings persistence, the focused settings
  round-trip/migration test passed, and formatting plus shell `cargo check` passed;
  the full shell suite was not rerun after that schema-only change. A previous
  parallel run encountered a transient Windows temporary-file lock in
  `persistent_cat_file_can_be_cancelled`; serialized rerun passed.

## Resume checklist

1. The latest checkpoints are on `codex/stage-01-foundation-integration`:
   `56cd793` adds the Activity feed and `21507e2` persists typography preferences.
   Both are pushed. Review `git status` before editing.
2. Finish the Appearance controls and apply UI font family/size across ordinary
   UI text, diff font family/size in unified and split diff rows, visible whitespace
   markers in diff content, and the editor preview. Keep special symbol/icon fonts
   intact. Verify persisted selections after restart.
3. Visually compare the screen and placement with `design/web/`, rebuild and reload
   the Windows app after the change, and request a narrow low-cost code review.
4. Keep Welcome-screen behavior deferred until the user resumes that work. Keep Git
   mutations, auth, and remote sync as placeholders until their phases.
5. Do not claim Phase 01.2, Phase 01.3, or Stage 01 complete from the UI work. Phase
   01.2 still needs cancellation-safe stdin scheduling and a worker boundary test;
   Phase 01.3 still needs its documented shell behavior and Windows GUI gates.

## Native implementation handoff

- Architecture decision D02 requires a Rust native UI. GPUI 0.2.2 is the accepted Stage 00 candidate with the documented Windows limitations. Phase 01.3 specifies lifecycle, settings, command palette, and Windows verification gates.
- `crates/xgit/src/bin/shell.rs` and its Cargo feature accompany this handoff. The native shell has been incrementally implemented and visually launched on Windows; see “Native UI progress at pause.”
- Continue using repository snapshots and bounded background reads for screens whose phase supports them. Keep UI callbacks free of blocking Git work and keep unsupported actions visibly unavailable.
- Run `cargo fmt --check`, an appropriate `cargo check --locked --features shell --bin xgit-shell`, affected tests, and an actual Windows GUI review before claiming native UI progress. Record unavailable gates as such. Ask a lower usage model for a narrow UI code review after implementation, as requested by the user.
- Do not mark Phase 01.3 or Stage 01 complete until the phase evidence and Windows checks pass. Phase 01.2 remains in progress for blocked-stdin cancellation and worker-boundary verification.

## Git boundary at pause

The approved design was saved in commit `154ddfd`. Activity and typography settings
checkpoints are pushed on `codex/stage-01-foundation-integration`. No phase gate is
claimed by this UI handoff. The app is left open on Activity for visual review.
