# Stage 03: History graph and read-only diff workbench

Status: Planned  
Depends on: Stage 02  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Deliver a useful read-only Git client with fast history and accurate file inspection.

## Scope boundaries

Excluded from this stage: Interactive rebase, blame optimization and unlimited rendering of giant files.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 02 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 03.1: History traversal and graph

Status: Planned

### Development steps

Implement topological history paging, branch/tag decorations, search and graph lane continuation. Load recent history before deeper indexing. Represent shallow boundaries, merge parents and unborn histories explicitly.

### Testing steps

Test merge-heavy histories, octopus merges, disconnected refs, rewritten branches and pagination boundaries. Compare parent relationships with Git.

### Verification steps

Review graph screenshots at page boundaries; record first-page latency and memory at 10k/100k/1m commits.

### Completion criteria

Graph relationships remain correct while paging; the UI does not materialize all history rows.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/03.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 03.2: Diff model and renderer

Status: Planned

### Development steps

Implement staged/unstaged/commit comparisons, unified/side-by-side views, line numbers, whitespace toggles and syntax highlighting. Keep patch bytes separate from visual normalization. Bound huge-file work and detect binary content.

### Testing steps

Test additions/deletions, no final newline, CRLF, Unicode, invalid text, binary files, renames and very long lines. Compare logical changes to Git with explicit diff settings.

### Verification steps

Verify selection/copy and scrolling on Windows; inspect memory for large diffs and ensure the selected comparison is clearly labeled.

### Completion criteria

Diffs are accurate, bounded and navigable; unsupported content gets a clear fallback.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/03.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 03.3: Object cache and inspection

Status: Planned

### Development steps

Add reusable cat-file reads, bounded immutable object caching, historical tree browsing and file/commit detail panels. Key mutable comparisons by repository generation and comparison inputs; invalidate on ref changes.

### Testing steps

Test cache eviction, object disappearance after maintenance, process restart and rapidly changing selections. Ensure preview never invokes external textconv/diff helpers for untrusted repos.

### Verification steps

Compare warm/cold reads and cache sizes; verify no private content enters telemetry.

### Completion criteria

Read-only workbench is usable without hosting accounts, and caches can be deleted/rebuilt.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/03.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Read-only milestone passes correctness and responsiveness checks on Windows before write features begin.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-03/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
