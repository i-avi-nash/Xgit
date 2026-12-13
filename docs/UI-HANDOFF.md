# Approved UI handoff

Saved: 2026-12-06; updated 2026-12-13 (Asia/Calcutta). Native UI development is
paused at the user's request. Resume from the handoff below.

## Approved design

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
  remain clearly marked as later work. Activity shows an honest empty state until
  operations are connected. Settings currently persists theme and shows unavailable
  placeholders for density and font preferences. Conflicts displays unresolved
  files beside a stage-preview placeholder; resolution is unavailable.
- Windows GUI reload reviews were performed for Welcome, Settings, Activity,
  Worktrees, and a populated Conflicts view backed by a disposable local repository.
  The Open repository picker was opened and canceled. No screenshot artifacts were
  added, so these are implementation checks, not phase evidence or visual sign-off.
- Verification at pause on Windows: `cargo check --locked --features shell
  --bin xgit-shell`, `cargo fmt --all -- --check`, and
  `cargo test --locked -p xgit --features shell -- --test-threads=1` passed.
  Serialized test results: 27 library passed / 1 ignored, 1 IME feasibility passed,
  24 shell tests passed. A previous parallel run encountered a transient Windows
  temporary-file lock in `persistent_cat_file_can_be_cancelled`; serial rerun passed.

## Resume checklist

1. Review current dirty files before editing. At pause, `crates/xgit/src/bin/shell.rs`
   contains ongoing UI work. `crates/xgit/src/lib.rs` and
   `crates/xgit/src/phase00_backend.rs` contain pre-existing backend work and were
   not part of the latest UI changes; preserve them.
2. Continue comparing each major UI screen with the approved prototype and reload
   the native app after each major change so the user can review it visually.
3. Remaining UI review areas include Settings parity and search, populated Activity,
   richer selectable conflict previews, and the remaining reference/action states.
   Keep Git mutations, auth, and remote sync as placeholders until their phases.
4. Do not claim Phase 01.2, Phase 01.3, or Stage 01 complete from the UI work. Phase
   01.2 still needs cancellation-safe stdin scheduling and a worker boundary test;
   Phase 01.3 still needs its documented shell behavior and Windows GUI gates.
5. The UI has not been committed or pushed at this pause point. Push only when the
   documented phase gates and delivery direction are satisfied.

## Native implementation handoff

- Architecture decision D02 requires a Rust native UI. GPUI 0.2.2 is the accepted Stage 00 candidate with the documented Windows limitations. Phase 01.3 specifies lifecycle, settings, command palette, and Windows verification gates.
- `crates/xgit/src/bin/shell.rs` and its Cargo feature accompany this handoff. The native shell has been incrementally implemented and visually launched on Windows; see “Native UI progress at pause.”
- Continue using repository snapshots and bounded background reads for screens whose phase supports them. Keep UI callbacks free of blocking Git work and keep unsupported actions visibly unavailable.
- Run `cargo fmt --check`, an appropriate `cargo check --locked --features shell --bin xgit-shell`, affected tests, and an actual Windows GUI review before claiming native UI progress. Record unavailable gates as such. Ask a lower usage model for a narrow UI code review after implementation, as requested by the user.
- Do not mark Phase 01.3 or Stage 01 complete until the phase evidence and Windows checks pass. Phase 01.2 remains in progress for blocked-stdin cancellation and worker-boundary verification.

## Git boundary at pause

The approved design was saved in commit `154ddfd`. Current UI and pre-existing Rust
work remain uncommitted on `codex/stage-01-foundation-integration`. No phase gate is
claimed by this UI handoff. See `git status` before resuming and preserve the existing
backend changes.
