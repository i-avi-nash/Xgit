# Delivery status

Updated: 2026-12-13

## Current state

The source-control UI design is approved. Its browser prototype is saved under
`design/web/` and the implementation handoff is in [UI handoff](UI-HANDOFF.md).
Native UI implementation remains paused. The minimal `xgit-shell` GPUI placeholder
builds on Windows, but the approved layout has not yet been ported or visually
verified. The design prototype is not phase evidence or a release build.

Phase 00.1 is merged to `main` at `8e33ac0`: minimal Rust workspace, Windows CI,
deterministic fixtures and Git CLI measurement harness.
Rust 1.91.1, MSVC and the Windows SDK were used; local Rust build checks passed.
Revision 2 smoke, small, medium and stress fixture pairs passed. The merged main commit
`8e33ac0` has green hosted Windows CI ([run 45978715257](https://github.com/i-avi-nash/Xgit/actions/runs/45978715257)).
Desktop Git CLI benchmarks and raw samples are retained in phase evidence.
Phase 00.1 is complete. Phase 00.2 has passed core Windows desktop smoke verification:
100,000-row rendering, keyboard/pointer navigation, scrolling, history copy, Unicode
paste/select/copy, and Intel-UHD launch behavior. Verification corrected the IME probe's
Windows clipboard bindings. Phase 00.2 is accepted with user-deferred limitations: live
IME composition, 150%/200% DPI, multi-monitor, RDP, presentation-performance captures,
Narrator, and high contrast. These are not passed compatibility claims.

| Stage | Status | Completed phases | Evidence |
|---|---|---|---|
| [00 Windows feasibility and performance baseline](stages/00-feasibility.md) | Complete with documented Phase 00.2 user-deferred limitations | 00.1, 00.2, 00.3 | [00.1 evidence](evidence/00.1.md), [00.2 evidence](evidence/00.2.md), [00.3 evidence](evidence/00.3.md) |
| [01 Application foundation and Windows shell](stages/01-foundation.md) | In progress; 01.1 complete, 01.2 and 01.3 open | 01.1 | [01.1 evidence](evidence/01.1.md), [01.2 evidence](evidence/01.2.md) |
| [02 Repository discovery and working-tree status](stages/02-repository-status.md) | Planned | None | Not run |
| [03 History graph and read-only diff workbench](stages/03-history-diff.md) | Planned | None | Not run |
| [04 Staging, commits and safe local operations](stages/04-local-changes.md) | Planned | None | Not run |
| [05 Authentication and remote synchronization](stages/05-remote-auth.md) | Planned | None | Not run |
| [06 Merge, rebase, conflicts and recovery](stages/06-conflicts-recovery.md) | Planned | None | Not run |
| [07 Git compatibility and Windows reliability](stages/07-git-compatibility.md) | Planned | None | Not run |
| [08 Performance hardening and public beta](stages/08-performance-beta.md) | Planned | None | Not run |
| [09 Advanced workflows after beta](stages/09-advanced-workflows.md) | Planned | None | Not run |

## Next action

Resume the approved native UI implementation from [UI handoff](UI-HANDOFF.md) when
requested. Phase 01.2 still needs cancellation-safe stdin scheduling and a worker
boundary test. Phase 01.3 needs the documented shell behavior and Windows GUI gates.
Retain the Phase 00.2 deferred Windows environments as explicit limitations.

## Open decisions and dependencies

- GPUI is the accepted Phase 00.2 feasibility candidate, with explicitly deferred Windows-environment limitations.
- The pinned GPUI 0.2.2 candidate source has no reviewed AccessKit/UIA integration, which is a deferred limitation under the 2026-11-29 user direction. This does not reject GPUI for the remaining feasibility checks. See [00.2 evidence](evidence/00.2.md#accessibility-limitation-and-deferral).
- Rust baseline pinned to 1.91.1; local fixture tests used Git 2.47.1.windows.2. Minimum supported Git and UI dependency versions remain undecided.
- Phase 00.2 did not verify 150%/200% DPI, multi-monitor, RDP, real IME composition, Narrator/high contrast, or presented-frame/GPU-memory behavior; these are user-deferred limitations, not supported-environment claims.
- Product license, signing provider and release credentials are not selected.
- Initial platform: Windows 11 x64. ARM64, WSL backend and network shares require separate evidence.
- No product name/trademark availability research is claimed by adopting the user-provided repository name.

## Phase update record

For each phase add its status, implementation PR/commit, evidence link, remaining blockers and next action.
Use docs/evidence/<phase-id>.md based on [the template](templates/PHASE-EVIDENCE.md).
Do not replace 'Not run' with 'Passed' until the recorded checks actually ran.
