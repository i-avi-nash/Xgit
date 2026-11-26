# Delivery status

Updated: 2026-11-26

## Current state

The staged plan is documented. No application implementation or runtime verification has been completed.
Documentation consistency checks do not count as phase completion.

| Stage | Status | Completed phases | Evidence |
|---|---|---|---|
| [00 Windows feasibility and performance baseline](stages/00-feasibility.md) | Planned | None | Not run |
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

Begin Stage 00, phase 00.1: introduce the Windows/MSVC workspace, CI baseline and deterministic benchmark fixture specification.
Then implement the GPUI feasibility prototype before finalizing the UI framework.
Read [Stage 00](stages/00-feasibility.md) and [testing requirements](TESTING.md) first.

## Open decisions and dependencies

- GPUI is a candidate, not yet verified for Xgit.
- Exact Rust/Git/UI dependency versions and minimum supported Git version require the Stage 00 investigation.
- Windows desktop access is required for graphics/input/accessibility/performance verification; Linux-only results are insufficient.
- Product license, signing provider and release credentials are not selected.
- Initial platform: Windows 11 x64. ARM64, WSL backend and network shares require separate evidence.
- No product name/trademark availability research is claimed by adopting the user-provided repository name.

## Phase update record

For each phase add its status, implementation PR/commit, evidence link, remaining blockers and next action.
Use docs/evidence/<phase-id>.md based on [the template](templates/PHASE-EVIDENCE.md).
Do not replace 'Not run' with 'Passed' until the recorded checks actually ran.
