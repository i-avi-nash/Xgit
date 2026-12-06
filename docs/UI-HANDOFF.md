# Approved UI handoff

Saved: 2026-12-06 (Asia/Calcutta). Work paused at the user's request.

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

## Native implementation handoff

- Architecture decision D02 requires a Rust native UI. GPUI 0.2.2 is the accepted Stage 00 candidate with the documented Windows limitations. Phase 01.3 specifies lifecycle, settings, command palette, and Windows verification gates.
- `crates/xgit/src/bin/shell.rs` and its Cargo feature are uncommitted pre-existing work. The file still contains the minimal “No repository is open” shell. A proposed replacement patch did **not** apply; no approved-layout native implementation or build was completed in this handoff.
- On resume, first inspect the existing dirty Rust and phase files. Build the native shell incrementally with sample data and clear placeholders. Replace sample panes with repository snapshots as their phases land. Keep UI callbacks free of blocking Git work.
- Run `cargo fmt --check`, an appropriate `cargo check --locked --features shell --bin xgit-shell`, affected tests, and an actual Windows GUI review before claiming native UI progress. Record unavailable gates as such. Ask a lower usage model for a narrow UI code review after implementation, as requested by the user.
- Do not mark Phase 01.3 or Stage 01 complete until the phase evidence and Windows checks pass. The current `docs/STATUS.md` Phase 01.2 line conflicts with uncommitted `docs/evidence/01.2.md` and `docs/stages/01-foundation.md` corrections; reconcile before further phase claims.

## Git boundary at pause

Only the design prototype and this documentation are being saved in the handoff commit. Preserve unrelated uncommitted `crates/xgit/Cargo.toml`, `crates/xgit/src/bin/shell.rs`, `docs/evidence/01.2.md`, and `docs/stages/01-foundation.md` exactly as found.
