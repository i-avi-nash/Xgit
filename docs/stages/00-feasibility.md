# Stage 00: Windows feasibility and performance baseline

Status: In progress; phase 00.1 verification blocked
Depends on: None  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Prove the Windows rendering and Git execution approach before choosing permanent dependencies.

## Scope boundaries

Excluded from this stage: Production mutations, network authentication and a polished application.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Repository accessible; product direction accepted. Record toolchain and Windows verification availability before claiming progress.

## Phase 00.1: Build and benchmark harness

Status: Implemented; verification blocked. See [evidence](../evidence/00.1.md).

### Development steps

Create an MSVC Rust workspace and Windows CI job; record toolchain, Git version and hardware. Build deterministic repository generators with fixed seeds and no network dependency. Define cold-process and warm-cache runs separately.

### Testing steps

Generate small, medium and stress repositories twice; compare file counts, commit counts and fixture manifests. Confirm CI runs on Windows and artifacts identify the tested revision.

### Verification steps

Retain a clean-machine build log and fixture manifests; run the harness on the reference Windows machine.

### Completion criteria

A reproducible Windows baseline exists; no performance result is inferred from Linux.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/00.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 00.2: Native UI feasibility

Status: Planned

### Development steps

Prototype GPUI history rows, graph edges and side-by-side text with viewport virtualization. Exercise 100,000 synthetic rows without allocating one widget per row. Pin the candidate dependency revision; compare Iced only if acceptance criteria fail.

### Testing steps

Test keyboard traversal, selection/copy, Unicode/IME, Narrator, high contrast, 100/150/200% DPI, monitor changes, Intel integrated graphics and Remote Desktop. Measure visible frames and idle redraws.

### Verification steps

Capture recordings and p50/p95 timings, working-set and GPU-memory observations. Record all accessibility and graphics limitations.

### Completion criteria

Choose GPUI only if essential input/accessibility/display behavior passes; otherwise document and test the replacement. No silent accessibility waiver.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/00.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 00.3: Git backend spike and decision

Status: Planned

### Development steps

Prototype structured status, paged history and persistent cat-file reads using Git CLI. Compare a narrow gix object/history reader against the same fixtures. Record Git distribution and minimum-version strategy in a dated decision.

### Testing steps

Compare output correctness with Git; test cancellation, missing Git, malformed output, long paths and large blobs. Measure process startup separately from repository work.

### Verification steps

Publish architecture decisions with evidence, pinned versions and unsupported cases. Include dependency license inventory without choosing the product license implicitly.

### Completion criteria

CLI baseline accepted; gix remains optional unless a measured gain and parity evidence justify it. UI and backend decisions are recorded.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/00.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Windows feasibility results and chosen UI/backend decisions are documented. This stage is not complete merely because a window renders.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-00/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
