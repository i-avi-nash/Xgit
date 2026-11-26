# Stage 05: Authentication and remote synchronization

Status: Planned  
Depends on: Stage 04  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Clone and synchronize reliably with supported Git hosts while keeping credentials private.

## Scope boundaries

Excluded from this stage: PR reviews, provider-specific APIs and automatically managing users' SSH keys.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 04 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 05.1: Transport identity and credentials

Status: Planned

### Development steps

Discover supported Git/GCM and configured SSH client/agent. Support account-specific repository identities and interactive authentication. Store app-owned API secrets separately in OS-backed storage; redact URLs and process output.

### Testing steps

Test HTTPS and SSH independently, expired credentials, multiple accounts, denied access and prompt cancellation. Use fake helpers in CI; real credentials only in opt-in test environments.

### Verification steps

Verify HTTPS/GCM and SSH on Windows with disposable remote repositories; inspect logs and crash reports for secrets.

### Completion criteria

Authentication works without plaintext credential storage or embedding secrets in command arguments.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/05.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 05.2: Clone, remotes and fetch

Status: Planned

### Development steps

Implement clone progress/cancellation and incomplete-destination handling, remote CRUD, fetch/prune and ahead/behind refresh. Make background fetch configurable and avoid surprising prompts.

### Testing steps

Test invalid URLs, unavailable networks, interrupted clone, remote deletion, rejected credentials and concurrent refresh. Verify no arbitrary existing destination is deleted during cleanup.

### Verification steps

Clone and fetch from controlled remotes; repeat offline and reconnect; inspect filesystem cleanup.

### Completion criteria

Network failures are actionable, local work remains usable, and repository state is re-read after interrupted work.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/05.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 05.3: Push and explicit pull strategies

Status: Planned

### Development steps

Implement upstream publishing, push, explicit fast-forward/merge/rebase pull choices and deliberate force-with-lease using captured expected remote OIDs. Separate fetch results from worktree changes; do not retry uncertain mutations blindly.

### Testing steps

Test non-fast-forward rejection, remote advancement, divergent branches, protected branches, network loss after acceptance and force-lease mismatch.

### Verification steps

Verify local/remote refs after each scenario using an independent clone; show conflicting pull states correctly.

### Completion criteria

No silent force push, reset or merge-policy change; uncertain outcomes are reconciled before retry.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/05.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

HTTPS and SSH workflows, offline behavior and remote-race tests pass on Windows.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-05/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
