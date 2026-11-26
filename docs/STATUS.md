# Delivery status

Updated: 2026-11-26

## Current state

Phase 00.1 implementation is present on `codex/stage-00-build-baseline`: minimal Rust
workspace, Windows CI, deterministic fixtures and Git CLI measurement harness.
Rust 1.91.1, MSVC and the Windows SDK are installed; all local Rust build checks pass.
Revision 2 smoke/small fixture pairs pass. Hosted CI and medium/stress verification
are in progress. The earlier revision 1 Git baseline is retained as historical evidence.
No phase is complete and no native UI is implemented.

| Stage | Status | Completed phases | Evidence |
|---|---|---|---|
| [00 Windows feasibility and performance baseline](stages/00-feasibility.md) | In progress; 00.1 verification blocked | None | [00.1 evidence](evidence/00.1.md) |
| [01 Application foundation and Windows shell](stages/01-foundation.md) | Planned | None | Not run |
| [02 Repository discovery and working-tree status](stages/02-repository-status.md) | Planned | None | Not run |
| [03 History graph and read-only diff workbench](stages/03-history-diff.md) | Planned | None | Not run |
| [04 Staging, commits and safe local operations](stages/04-local-changes.md) | Planned | None | Not run |
| [05 Authentication and remote synchronization](stages/05-remote-auth.md) | Planned | None | Not run |
| [06 Merge, rebase, conflicts and recovery](stages/06-conflicts-recovery.md) | Planned | None | Not run |
| [07 Git compatibility and Windows reliability](stages/07-git-compatibility.md) | Planned | None | Not run |
| [08 Performance hardening and public beta](stages/08-performance-beta.md) | Planned | None | Not run |
| [09 Advanced workflows after beta](stages/09-advanced-workflows.md) | Planned | None | Not run |

## Next action

Finish Phase 00.1 verification: push the implementation branch to run hosted Windows CI,
finish medium/stress pair checks on E:, and retain revision 2 baseline measurements.
See [commands](BENCHMARKS.md) and [evidence](evidence/00.1.md).
Continue to the GPUI feasibility prototype after prerequisite evidence is available.

## Open decisions and dependencies

- GPUI is a candidate, not yet verified for Xgit.
- Rust baseline pinned to 1.91.1; local fixture tests used Git 2.47.1.windows.2. Minimum supported Git and UI dependency versions remain undecided.
- Windows desktop access is required for graphics/input/accessibility/performance verification; Linux-only results are insufficient.
- Product license, signing provider and release credentials are not selected.
- Initial platform: Windows 11 x64. ARM64, WSL backend and network shares require separate evidence.
- No product name/trademark availability research is claimed by adopting the user-provided repository name.

## Phase update record

For each phase add its status, implementation PR/commit, evidence link, remaining blockers and next action.
Use docs/evidence/<phase-id>.md based on [the template](templates/PHASE-EVIDENCE.md).
Do not replace 'Not run' with 'Passed' until the recorded checks actually ran.
