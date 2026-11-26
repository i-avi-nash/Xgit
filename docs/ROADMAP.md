# Xgit staged delivery plan

Date: 2026-11-26  
Status: phase 00.1 baseline implemented with partial Windows verification; no phase completion gates passed.

## Outcome

A Windows Git workbench that is quick to open, responsive during Git operations, accurate about repository state, and safe with users' work. Performance targets are hypotheses until measured on Windows.

## Delivery order

| Stage | Modules / phases | Depends on | Milestone |
|---|---|---|---|
| [00: Windows feasibility and performance baseline](stages/00-feasibility.md) | 00.1 Build and benchmark harness; 00.2 Native UI feasibility; 00.3 Git backend spike and decision | None | Foundation for next stage |
| [01: Application foundation and Windows shell](stages/01-foundation.md) | 01.1 Workspace and domain contracts; 01.2 Git process service and coordinator; 01.3 Windows shell and local settings | Stage 00 | Foundation for next stage |
| [02: Repository discovery and working-tree status](stages/02-repository-status.md) | 02.1 Repository discovery and workspace navigation; 02.2 Structured status and state snapshots; 02.3 Watcher and refresh service | Stage 01 | Foundation for next stage |
| [03: History graph and read-only diff workbench](stages/03-history-diff.md) | 03.1 History traversal and graph; 03.2 Diff model and renderer; 03.3 Object cache and inspection | Stage 02 | Read-only workbench |
| [04: Staging, commits and safe local operations](stages/04-local-changes.md) | 04.1 File and hunk staging; 04.2 Commit workflow and hooks; 04.3 Local branches, tags, stashes and discard | Stage 03 | Foundation for next stage |
| [05: Authentication and remote synchronization](stages/05-remote-auth.md) | 05.1 Transport identity and credentials; 05.2 Clone, remotes and fetch; 05.3 Push and explicit pull strategies | Stage 04 | Foundation for next stage |
| [06: Merge, rebase, conflicts and recovery](stages/06-conflicts-recovery.md) | 06.1 Operation state machines; 06.2 Conflict workbench; 06.3 Recovery and guarded reset | Stage 05 | Complete daily workflow |
| [07: Git compatibility and Windows reliability](stages/07-git-compatibility.md) | 07.1 Attributes, LFS, filters and signing; 07.2 Worktrees, submodules and repository formats; 07.3 Windows edge cases and coexistence | Stage 06 | Foundation for next stage |
| [08: Performance hardening and public beta](stages/08-performance-beta.md) | 08.1 Measure and optimize; 08.2 Installer and update pipeline; 08.3 Beta acceptance and handoff | Stage 07 | Public beta candidate |
| [09: Advanced workflows after beta](stages/09-advanced-workflows.md) | 09.1 History editing and investigation; 09.2 Advanced repository management; 09.3 Hosting and optional expansion | Stage 08 | Independent advanced releases |

## Stage versus phase

A stage groups a product outcome. Each numbered phase delivers a cohesive module with its own implementation, tests and verification.
Dependency order is the default. A later read-only investigation may proceed early, but do not claim its stage complete while prerequisite gates are open.

Phase lifecycle: Planned → In progress → Implemented → Verified → Complete. Use Blocked when required evidence or access is missing.
Implemented does not mean verified. A stage is complete only when every required phase and its stage exit gate have evidence.

## Working agreement

1. Select the next uncompleted phase in STATUS.md; read its plan and architecture constraints.
2. Define the concrete behavior and supported cases before coding.
3. Implement a bounded module on a focused branch, keeping independent concerns separate.
4. Run meaningful unit/integration checks plus the phase-specific Windows verification.
5. Record tested commit, environment, commands, results, artifacts, limitations and regressions in a phase evidence document.
6. Update STATUS.md and link the evidence. Keep failed/blocked checks visible.
7. Merge through normal review and start the next phase. A release requires its own artifact verification.
8. Re-plan when evidence changes a design; retain the reason and affected dependencies.

## Release scope

The first public beta comprises stages 00–08. First-release functionality includes:
repository tabs and discovery; status; virtualized history; staged/unstaged diffs; file/hunk/line staging;
commits/amend and configured signing/hooks; local branches/tags/stashes; clone/fetch/push/pull;
merge/basic rebase/cherry-pick/revert; conflict resolution; reflog and protected discard;
LFS/attributes compatibility; worktree and submodule detection/navigation; Windows packaging and updates.

Stage 09 adds interactive history editing, investigation, advanced worktree/submodule management,
sparse/partial controls, patch workflows and hosting APIs. Unsupported repository modes must be detected early,
even when full management is deferred.

## Explicit scope boundaries

- No custom Git implementation or Git hosting service.
- No full debugger/compiler/language-server IDE in the first release.
- No mandatory AI, cloud account, subscription service or telemetry for local work.
- No macOS/Linux release commitment; keep domain logic portable when inexpensive.
- No automatic destructive cleanup, force push, conflict resolution or history rewriting.
- WSL repositories and network shares need explicit support decisions; native NTFS is the initial primary test environment.

## Planning estimates

Stages 00–08 roughly map to a 4–7 month full-time solo-development estimate, not a delivery promise.
Re-estimate after Stage 00 and after the read-only milestone using actual throughput.
Accessibility, signing setup, UI maturity and Windows-only edge cases can change the estimate.

## Completion policy

A failed correctness check cannot be waived because a benchmark is faster.
Missing Windows access means Windows verification is blocked, not passed by Linux tests.
Record residual limitations; public claims must match the tested support matrix.
