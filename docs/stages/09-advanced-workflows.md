# Stage 09: Advanced workflows after beta

Status: Planned  
Depends on: Stage 08  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Expand module by module without sacrificing the established performance and reliability budget.

## Scope boundaries

Excluded from this stage: Automatic AI mutations, full language-server/debugger IDE, and unreviewed third-party plugin execution.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 08 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 09.1: History editing and investigation

Status: Planned

### Development steps

Implement interactive rebase todo editing, reorder/squash/fixup/reword/drop, before/after comparison, blame, file history and bisect. Reuse recovery checkpoints and operation states; do not execute arbitrary todo shell commands from the UI.

### Testing steps

Test reorder dependencies, conflicts, empty commits, signatures invalidated by rewrite, shallow history and rename tracking. Validate rewritten trees and parent structure.

### Verification steps

Demonstrate one complete history cleanup and recovery, plus blame/bisect fixtures; benchmark newly expensive reads.

### Completion criteria

Each feature has independent evidence and can ship separately; history rewrite effects are explicit.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/09.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 09.2: Advanced repository management

Status: Planned

### Development steps

Implement worktree create/remove/lock, submodule update/init, sparse-checkout/partial-clone controls, patch import/export, bundles and maintenance visibility. Define safe dirty-worktree/submodule handling.

### Testing steps

Test shared refs/locks, dirty removals, offline partial objects, patch conflicts and failed maintenance. Verify imported/exported content with Git.

### Verification steps

Run isolated end-to-end demonstrations and record compatibility changes.

### Completion criteria

Advanced operations obey existing data-preservation and scheduling rules; no hidden automatic maintenance.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/09.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 09.3: Hosting and optional expansion

Status: Planned

### Development steps

Add GitHub adapter for PR links/create/checkout and CI status, with scoped API authentication separate from Git transport. Define adapters for GitLab/Azure/Bitbucket. Evaluate ARM64, image diff and WSL backend as separately gated follow-ups; keep AI/plugins/full IDE outside initial scope.

### Testing steps

Test revoked tokens, pagination, rate limits, enterprise endpoints, untrusted PR refs and offline behavior using contract tests plus opt-in host checks.

### Verification steps

Verify provider data refresh/caching, secret redaction and minimum scopes; require fresh Windows ARM64 or WSL evidence before claiming support.

### Completion criteria

Provider features fail independently of local Git; optional expansions require their own plan and acceptance evidence.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/09.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Complete only the individually selected modules; beta completion does not imply this entire backlog is complete.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-09/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
