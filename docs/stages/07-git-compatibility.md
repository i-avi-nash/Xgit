# Stage 07: Git compatibility and Windows reliability

Status: Planned  
Depends on: Stage 06  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Establish a declared support matrix and predictable behavior for real-world Windows repositories.

## Scope boundaries

Excluded from this stage: Full worktree/submodule management and a WSL-side backend.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 06 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 07.1: Attributes, LFS, filters and signing

Status: Planned

### Development steps

Validate .gitattributes, ignore precedence, clean/smudge behavior, configured hooks, GPG/SSH signing and LFS pointers/hydration through the selected Git distribution. Define trust prompts and missing-tool remediation.

### Testing steps

Test CRLF round-trips, LFS unavailable/offline, failed filters, missing executables and signed commits/tags. Ensure untrusted previews do not execute configured programs.

### Verification steps

Record tool versions and exact support results on Windows; verify LFS objects versus pointer text.

### Completion criteria

Supported workflows preserve Git semantics; missing integrations fail visibly without corrupting content.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/07.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 07.2: Worktrees, submodules and repository formats

Status: Planned

### Development steps

Support detection/list/open of linked worktrees and submodule status/navigation. Define capability probes for shallow/sparse/partial repositories, SHA-256 and reftable; fall back to CLI or clearly block unsupported operations.

### Testing steps

Test .git indirection, common-dir locking, dirty submodules, detached submodule HEAD and missing promisor objects. Exercise format variants supported by the selected Git version.

### Verification steps

Publish the support matrix with full, limited or unsupported labels and concrete evidence references.

### Completion criteria

No unsupported repository is treated as an ordinary clean repository; object IDs are not fixed at 40 characters.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/07.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 07.3: Windows edge cases and coexistence

Status: Planned

### Development steps

Handle long paths, case-only renames, junctions, symlink limitations, file locks and transient antivirus contention. Verify external IDE/Git coexistence, sleep/resume, display changes, accessibility and network-share detection.

### Testing steps

Run Windows-specific fixtures, forced sharing violations, watcher overflow and competing Git commands. Test no-network-share/WSL support messaging where support is deferred.

### Verification steps

Complete manual Windows acceptance matrix; inspect behavior in Visual Studio/VS Code workflows.

### Completion criteria

Declared Windows behaviors pass; unsupported WSL/network-share paths are explained rather than silently mismanaged.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/07.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Support matrix is evidence-backed and all first-release compatibility cases pass.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-07/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
