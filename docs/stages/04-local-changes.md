# Stage 04: Staging, commits and safe local operations

Status: Planned  
Depends on: Stage 03  
Owner: project maintainer / implementing contributor  
Tracking: [current status](../STATUS.md)

## Outcome

Support daily local work without losing or unintentionally staging changes.

## Scope boundaries

Excluded from this stage: Remote operations and automatic history rewriting.
Read the [architecture](../ARCHITECTURE.md) and [testing strategy](../TESTING.md) before implementation.

## Entry gate

Required exit gates for Stage 03 have evidence. If unavailable, record a blocker and limit work to independent preparation.

## Phase 04.1: File and hunk staging

Status: Planned

### Development steps

Implement stage/unstage files and hunks, then selected lines. Revalidate index/worktree identities before patch application; reject stale selections and refresh. Preserve original bytes, modes and unrelated changes.

### Testing steps

Verify exact index blobs for mixed edits, adjacent hunks, staged+unstaged edits, CRLF, renames, deletions and no-final-newline. Race an external file/index edit against apply.

### Verification steps

Compare pre/post index and worktree snapshots in disposable repos; demonstrate stale patch rejection.

### Completion criteria

Only selected content changes in the index; unrelated worktree bytes remain intact.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/04.1.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 04.2: Commit workflow and hooks

Status: Planned

### Development steps

Implement commit composer, message persistence, identity selection, templates/trailers, commit/amend and configured signing. Route mutations through Git and expose hook/signing progress and failures. Gate external tool execution by repository trust.

### Testing steps

Test failing hooks, missing signing keys, cancelled prompts, empty messages, unborn branch commit and amend. Verify commit tree, parent, author and message with Git.

### Verification steps

Perform a signed commit on a configured Windows test profile and a deliberately failed hook; preserve user input on failure.

### Completion criteria

Commits match the intended index and metadata; failure never reports success or drops the draft.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/04.2.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Phase 04.3: Local branches, tags, stashes and discard

Status: Planned

### Development steps

Implement init, branch/tag create/rename/delete, switch, stash inspect/apply/pop and guarded discard. Back up eligible discarded content with retention settings; never advertise reflog as recovery for unstaged edits. Validate dirty-tree effects before branch switches.

### Testing steps

Test untracked stash contents, stash apply conflicts, failed switch, deleting current branch, case-only names and backup failure/disk-full. Verify failed stash pop retains recoverability.

### Verification steps

Run an end-to-end local workflow and restore a discarded file from the app backup; inspect operation journal.

### Completion criteria

Local operations expose consequences and preserve recoverable user data; backup failure blocks destructive discard unless the user explicitly chooses a documented alternative.

### Required evidence

Record implementation commit/PR, exact checks and results, relevant Windows environment, artifacts and limitations in `docs/evidence/04.3.md`, using the [phase template](../templates/PHASE-EVIDENCE.md).
Do not mark this phase complete based on implementation alone.

## Stage exit gate

Local daily workflow passes exact-content tests and failure-recovery demonstrations.

- [ ] Every required phase has linked evidence and no unresolved blocking failure.
- [ ] Correctness and affected regression tests pass on the recorded commit.
- [ ] Required Windows verification is complete; absent access remains a blocker.
- [ ] Performance impact and recovery behavior are recorded where relevant.
- [ ] [STATUS.md](../STATUS.md) reflects actual results and next work.

## Review and delivery

Use focused phase/module branches, for example `stage-04/<module>`, with reviewable PRs.
Describe behavior, supported cases, validation and remaining limitations.
Update plans if evidence changes the design; do not silently broaden scope or weaken data-preservation rules.
