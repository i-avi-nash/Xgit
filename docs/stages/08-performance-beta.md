# Stage 08: Performance hardening and public beta

Status: Planned  
Depends on: Stage 07  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Ship a verifiable Windows beta with measured performance, secure delivery and reliable updates.

## Scope boundaries

Excluded from this stage: Claims of fastest client, ARM64 release and advanced hosting integrations.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 07 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 08.1: Measure and optimize

Status: Planned

### Development steps

Profile startup, status, history, diff, cache and idle behavior. Optimize measured bottlenecks, evaluate supported fsmonitor/untracked-cache settings per repository and add gix reads only behind parity-tested fallback. Keep release and debug measurements separate.

### Testing steps

Run repeated cold/warm small/medium/stress workloads; record p50/p95, allocations, memory, CPU, disk and GPU observations. Run correctness fixtures through every enabled backend.

### Verification steps

Compare fixed hardware and fixture revisions against Stage 00 baseline and previous build; retain raw measurements.

### Completion criteria

Targets are met or explicitly revised with evidence; no unsupported speed claims or correctness regressions.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/08.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 08.2: Installer and update pipeline

Status: Planned

### Development steps

Produce Windows x64 release artifacts with version metadata, dependency notices and signing/update verification design. Implement per-user install/uninstall and interrupted-update recovery. Acquire signing credentials through normal secure release setup, never commit them.

### Testing steps

Test clean install, upgrade, corrupt/tampered download rejection, update interruption, offline launch, uninstall and settings retention. Inventory bundled Git/GCM/LFS components and license obligations.

### Verification steps

Verify artifact checksums/signatures on a clean Windows machine and publish a release evidence manifest. Keep test unsigned builds clearly marked.

### Completion criteria

Public distribution waits for the declared signing/update safeguards and clean-machine acceptance; missing credentials are recorded blockers.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/08.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 08.3: Beta acceptance and handoff

Status: Planned

### Development steps

Run the complete daily workflow matrix and accessibility pass. Add privacy settings, opt-in diagnostics, support instructions and known limitations. Keep sources/diffs/tokens out of telemetry by default. Prepare changelog and rollback instructions.

### Testing steps

Execute crash/failure scenarios, sustained repository switching and realistic large-repo sessions. Triage severity and rerun impacted tests after fixes.

### Verification steps

Review evidence by commit and artifact hash; obtain a release decision based on recorded gates.

### Completion criteria

No open data-loss/security-critical defects; Windows artifacts and known limitations are reviewable. Do not mark beta released until actually published.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/08.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Release checklist and signed artifact verification pass; measured results are published with scope and limitations.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-08/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
