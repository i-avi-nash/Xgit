# Stage 02: Repository discovery and working-tree status

Status: In progress
Depends on: Stage 01  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Open real repositories and show accurate, incrementally refreshed state.

## Scope boundaries

Excluded from this stage: Staging, committing, and full submodule/worktree management.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 01 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 02.1: Repository discovery and workspace navigation

Status: In progress

### Development steps

Implement create/open discovery contracts, recent repositories, favorites and repository tabs. Resolve .git directories/files and common directories; recognize linked worktrees, bare repositories and unsupported formats. Keep create execution for the mutation stage.

### Testing steps

Test nested directories, moved repositories, missing paths, unborn HEAD, linked worktrees, bare repos, long/Unicode paths and access denial.

### Verification steps

Open fixtures and a disposable clone of a real .NET/React repository; verify actual repository roots and common-dir identities.

### Completion criteria

Supported repositories open correctly; unsupported modes are explained without mutation.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/02.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 02.2: Structured status and state snapshots

Status: Planned

### Development steps

Parse porcelain v2 NUL-delimited output. Model index and worktree changes separately, untracked paths, renames and unmerged entries. Detect merge/rebase/cherry-pick states, detached HEAD and upstream information.

### Testing steps

Compare fixtures with Git for staged+unstaged edits to one file, renames, deletions, conflicts, CRLF and unusual names. Fuzz parser framing and malformed/truncated records.

### Verification steps

Record fixture comparisons; confirm staged and unstaged contents never collapse into one ambiguous state.

### Completion criteria

No known status mismatch in supported fixtures; malformed output yields an error rather than incorrect clean status.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/02.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 02.3: Watcher and refresh service

Status: Planned

### Development steps

Debounce notifications; watch worktree and relevant Git metadata. Invalidate status on index/HEAD/config/ignore changes. Reconcile after focus, sleep/resume, overflow and external Git operations. Pause unnecessary inactive-repository scans.

### Testing steps

Test event storms, missed notifications, index replacement, external checkout, changed ignore rules and rapid tab switching.

### Verification steps

Measure scan counts and stale-result rejection; manually verify changes from an external editor and terminal.

### Completion criteria

UI eventually reconciles to Git truth without polling continuously or applying stale results.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/02.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Status is correct under external edits and Git operations; refresh cost and latency have recorded baselines.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-02/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
