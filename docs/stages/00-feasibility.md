# Stage 00: Windows feasibility and performance baseline

Status: Complete; phases 00.1, 00.2, and 00.3 accepted. Phase 00.2 retains documented user-deferred environment and performance limitations.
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

Status: Complete. See [evidence](../evidence/00.1.md).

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

Status: Complete with documented user-deferred environment and performance limitations. Core Windows keyboard, pointer, scrolling, history/diff copy, Unicode paste, and Intel-UHD smoke checks passed.

### Development steps

Prototype GPUI history rows, graph edges and side-by-side text with viewport virtualization. Exercise 100,000 synthetic rows without allocating one widget per row. Pin the candidate dependency revision; compare another framework only if the remaining, non-deferred acceptance criteria fail.

### Testing steps

Test keyboard traversal, selection/copy, Unicode/IME, 100/150/200% DPI, monitor changes, Intel integrated graphics and Remote Desktop. Measure visible frames and idle redraws. Narrator/high contrast are deferred by user direction (2026-11-29); live IME composition, 150%/200% DPI, monitor change, RDP, and performance captures are deferred by user direction (2026-12-01). Document each as a limitation, not a pass.

### Verification steps

Capture recordings and p50/p95 timings, working-set and GPU-memory observations. Record graphics limitations and the deferred accessibility limitation.

### Completion criteria

Assess GPUI for the available input, display, graphics and performance criteria. Narrator/high contrast are explicitly deferred by user direction (2026-11-29); live IME composition, 150%/200% DPI, monitor change, RDP, and performance captures are deferred by user direction (2026-12-01). Retain every limitation in evidence and do not imply that deferred checks passed.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/00.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 00.3: Git backend spike and decision

Status: Complete; Git CLI baseline selected after local Windows validation of CLI/gix parity, cancellation, long path, malformed protocol, large blob, and separate startup/repository-work measurements.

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
- [ ] Required Windows verification is complete; absent access remains a blocker. User-deferred Narrator/high-contrast checks are excluded from this phase gate.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-00/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
