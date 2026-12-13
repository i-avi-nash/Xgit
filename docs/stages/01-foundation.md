# Stage 01: Application foundation and Windows shell

Status: In progress; Phase 01.1 complete, Phase 01.2 next
Depends on: Stage 00  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Build a responsive application skeleton with testable domain boundaries and safe process execution.

## Scope boundaries

Excluded from this stage: Actual repository mutations and hosting-provider APIs.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 00 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 01.1: Workspace and domain contracts

Status: Complete

### Development steps

Create app, ui, domain, git_backend, repo_service, cache, platform_windows and test_support boundaries. Define repository identities, operation states, typed errors and opaque object IDs without assuming SHA-1 length.

Current implementation is deliberately limited to the real `domain` and `repo_service`
boundaries. Empty placeholder modules/crates are not created. The UI, Git backend,
cache and Windows platform boundaries will be added only with their first concrete
responsibilities.

### Testing steps

Test state transitions and path preservation. Run formatting, linting and unit tests on Windows.

### Verification steps

Review dependencies for forbidden UI-to-process coupling; retain a build of the empty shell.

### Completion criteria

Core logic can be exercised without launching the GUI; errors carry useful context without secrets.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/01.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 01.2: Git process service and coordinator

Status: In progress; blocked-stdin cancellation and worker-boundary verification remain open

### Development steps

Implement explicit executable/argv execution, stdin/stdout/stderr handling, output limits, timeouts and child cleanup. Define per-common-Git-directory mutation queues, bounded readers, request generations and cancellation tokens. Use literal path handling where supported and validated refs/options.

### Testing steps

Test argument injection-shaped names, spaces, Unicode, stderr flooding, child failures and stale request results. Simulate two worktrees sharing one Git directory.

### Verification steps

Inspect command traces and process lifetimes; verify unrelated repositories remain responsive.

### Completion criteria

No shell interpolation, no UI-thread Git work, no concurrent conflicting mutations inside the application. External processes remain protected by Git locks and state revalidation.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/01.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 01.3: Windows shell and local settings

Status: In progress; a minimal GPUI shell stub is available, but the documented behavior and Windows verification remain open

### Development steps

Add window lifecycle, native dialogs, persisted window bounds/theme, command palette skeleton and redacted diagnostics. Store settings under user app data with versioned migrations and atomic writes.

### Testing steps

Test invalid settings, restart, off-screen windows, display changes, keyboard-only operation and failed writes.

### Verification steps

Run a clean-user launch and restart on Windows; inspect diagnostics for sensitive values.

### Completion criteria

Shell opens without a repository or network; broken settings recover safely and predictably.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/01.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Foundation checks pass on Windows, and the shell remains responsive while test tasks run.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-01/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
