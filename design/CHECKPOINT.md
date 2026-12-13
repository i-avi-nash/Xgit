# UI prototype checkpoint

Saved 2026-12-06 (Asia/Calcutta).

## Approved direction

The compact graphite workspace is approved as the visual source of truth. Buttons use approved A (Precision flat): flat fills, thin borders, small corners, muted sage primary. Workspace shows history and selected commit details. Changes shows the Fork-style vertically split Unstaged/Staged file pane, diff, and a commit form below the diff. Settings retains the same outer shell and adds inner category navigation. Earlier simplified design boards are superseded.

## Current deliverable

- `web/index.html`, `web/styles.css`, `web/app.js`: standalone web prototype; no build or external assets needed.
- `web/README.md`: route inventory and usage.
- `captures/`: 18 earlier screen captures at 1440 x 900. These predate the final Workspace and Changes refinements and must be refreshed before visual sign-off.
- Local server: `python -m http.server 4173 --bind 127.0.0.1 --directory design/web` from repository root. Open http://127.0.0.1:4173/#history. If the session server has ended, rerun this command.
- Toolbar ellipsis opens the screen/scenario review index; gear opens Settings; Ctrl+K opens command palette.

## Verified

Windows Edge 158.0.4370.61 through Playwright: all 18 routes render without observed page JavaScript errors or document-wide overflow at 1440 x 900. Workspace and Appearance also checked at 1280 x 800. Node syntax check passed.

Interaction checks passed: historical selection hides live composer; working-tree navigation restores it; sample commit; settings cancel restores saved size; settings save survives reload; palette opens and Escape dismisses; conflict Continue disabled until resolved; simulated commit failure preserves draft; modal Tab trapping; Escape restores invoking Push control; outside click dismisses review menu. Focus checks wait for deferred rendering to settle.

## Limits and next work

This is a design prototype, not a completed application phase. All Git operations are simulated; some secondary actions only show preview feedback. No real repository, credential or remote operations run. Full native Windows verification gates remain separate and incomplete.

The design is approved. Native implementation is paused at the user's request. Resume from `docs/UI-HANDOFF.md`; refresh route captures and consolidate appended JavaScript handlers as maintenance work when appropriate. Screenshots cover routes, not every dialog/scenario yet. The native GPUI implementation has not been built or verified for this design.

Existing unrelated dirty files must be preserved: crates/xgit/Cargo.toml, crates/xgit/src/bin/shell.rs, docs/evidence/01.2.md, docs/stages/01-foundation.md. The phase status documents contain an apparent 01.1/01.2 status inconsistency; reconcile against evidence during resumed development, not by declaring completion.
