# Stage 06: Merge, rebase, conflicts and recovery

Status: Planned  
Depends on: Stage 05  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Make complex Git operation states understandable and recoverable.

## Scope boundaries

Excluded from this stage: Interactive rebase editing, automated conflict decisions and a universal undo promise.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 05 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 06.1: Operation state machines

Status: Planned

### Development steps

Implement merge, basic rebase, cherry-pick and revert via Git, with state-specific continue/abort/skip controls. Detect operations started outside Xgit and recover state after restart. Journal intent and observed outcomes without claiming transactional rollback.

### Testing steps

Test clean/conflicting operations, multiple commits, empty results, external continuation and process interruption. Compare actual Git state after restart.

### Verification steps

Walk through each operation from start to completion and abort on disposable repositories.

### Completion criteria

Controls reflect real Git state; no automatic reset or destructive cleanup after crash.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/06.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 06.2: Conflict workbench

Status: Planned

### Development steps

Implement base/ours/theirs/result panels, editable result, conflict navigation and external tool integration. Explain ours/theirs in rebase context. Support add/add, modify/delete, rename and binary conflicts with explicit workflows.

### Testing steps

Verify index stages and final resolved bytes. Test CRLF, missing base, rename conflicts, external edits, invalid text and unresolved conflict markers.

### Verification steps

Resolve fixtures through UI and compare resulting trees to expected trees; test keyboard navigation and text editing accessibility.

### Completion criteria

User-selected resolution is what enters the index; unsupported conflicts never masquerade as resolved.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/06.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 06.3: Recovery and guarded reset

Status: Planned

### Development steps

Implement reflog browsing, recovery branches, operation log and clearly distinguished reset modes. Capture safe ref checkpoints for supported rewrites with retention policy; explain limits for untracked and unstaged data.

### Testing steps

Test recovering a dropped commit, interrupted rebase, lock contention and backup failure. Confirm reset/discard prompts enumerate affected data and do not promise universal undo.

### Verification steps

Demonstrate recovery after application termination and inspect repository with Git fsck where appropriate.

### Completion criteria

Recovery paths are documented and verified; existing Git locks are never silently removed.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/06.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Conflict and crash-recovery scenarios pass; unresolved data-loss defects block release.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-06/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
