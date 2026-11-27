# Testing, verification and performance strategy

Status: phase 00.1 fixture tests and Git CLI measurement harness exist; application
testing and acceptance budgets remain planned. See [harness usage](BENCHMARKS.md)
and [00.1 evidence](evidence/00.1.md).

## Evidence required

Every phase records:
tested commit; Windows version; CPU/RAM/GPU/storage; Rust/Git/helper versions; fixture seed/revision;
commands and exit codes; expected/actual results; logs or artifacts; unresolved issues and limitations.
Use [the template](templates/PHASE-EVIDENCE.md). Avoid secrets and private repository contents.

Automated tests establish reproducible behavior. Verification independently demonstrates the user-facing outcome.
Both are required where the stage plan calls for them. A screenshot alone does not prove repository correctness.

## Test layers

| Layer | Coverage |
|---|---|
| Unit/property | Parsers, state machines, graph continuity, generation rejection, paths and selection mapping |
| Repository integration | Real disposable Git repos; exact objects, refs, index stages and worktree bytes |
| Differential | Supported backend results compared against a pinned Git CLI with explicit settings |
| Process/failure | Timeouts, both output streams, helper failures, interruption, stale reads and external writes |
| Windows integration | NTFS paths, locks, MSVC build, credentials, display/input and OS storage |
| UI/manual | Keyboard/Narrator/IME, diff selection, graph interaction, workflows and error recovery |
| Performance | Repeated release-build benchmarks with raw timing and resource measurements |
| Release | Clean install/upgrade/uninstall, signatures, update rejection/recovery and offline operation |

When two Git diff algorithms legitimately differ, assert semantic output and document settings; do not demand byte equality without controlling those settings.
Never run destructive tests on a user's working repository. Use disposable clones or generated fixtures.

## Fixture matrix

| Category | Required scenarios |
|---|---|
| Basic | Empty/unborn repository, clean repo, additions, deletions, staged+unstaged edits |
| Paths/content | Spaces, tabs/newlines where supported, Unicode, long paths, case-only rename, CRLF, missing final newline, binary/large files |
| History | Linear, merge-heavy, octopus, disconnected refs, rewritten history, shallow boundaries |
| Operations | Merge/rebase/cherry-pick/revert conflict, restart, external continue, abort, uncertain push result |
| Layout | Linked worktrees, .git file, bare repo, dirty/nested submodules |
| Features | Attributes, ignore precedence, hooks, signing, LFS, sparse/partial clone |
| Formats | SHA-1; SHA-256/reftable capability checks against selected Git version |
| Faults | Lock contention, access denied, disk full, failed backup, watcher overflow, missing tool, malformed output |
| Network | Offline, reconnect, invalid credentials, remote advancement, non-fast-forward and lease rejection |

## Reproducible benchmark workloads

Initial fixture sizes are planning inputs; Stage 00 records exact file sizes and history shapes.

| Workload | Tracked files | Commits | Dirty files | Purpose |
|---|---:|---:|---:|---|
| Small | 1,000 | 1,000 | 10 | Everyday interaction |
| Medium | 20,000 | 100,000 | 100 | Large working tree and history |
| Stress | 100,000 | 1,000,000 | 1,000 | Bounded memory, cancellation and progressive rendering |

Also benchmark huge diffs, ignored build outputs and many untracked files separately.
Use deterministic commits, timestamps and content. Do not check giant fixture repositories into source control.

Reference hardware: Windows 11 x64, 16 GB RAM, SSD, integrated graphics; record the actual machine.
Separate first-launch/cold-process, warm-process and warm-cache results. A restarted process does not imply a cold OS file cache.
Run at least 20 measured iterations for routine benchmarks after documented warmup; use sufficiently long repeated samples for expensive stress workloads and disclose sample counts.
Report p50/p95 and raw results; do not discard failures or outliers without explanation.

## Proposed acceptance budgets

| Metric | Initial target | Scope |
|---|---|---|
| Warm launch to usable shell | <1 second p95 | Reference machine, release build, no blocking full-repo scan |
| Cached repository switch | <150 ms p95 | Data already cached; show refresh state honestly |
| Input response while tasks run | <50 ms p95 | Visible input response, not operation completion |
| Visible scroll frame time | Approximately 16.7 ms target | Measure dropped frames; no universal GPU claim |
| Small cached diff selection | <100 ms p95 | Define file/line-size bound in Stage 00 |
| Idle CPU | Near zero | Record actual sampling interval and background settings |
| Typical application memory | Aim <250 MB | Define workload; report child-process and GPU memory separately |
| Large-repo status | Establish baseline first | No arbitrary universal latency promise |

Freeze measured baselines after Stage 00. A repeatable >10% p95 regression triggers investigation, not an automatic statistically unsupported conclusion.
All optimizations rerun affected correctness fixtures. A gix backend must remain disabled for unsupported cases.

## CI introduction

Stage 00 introduces a Windows build/test workflow; Stage 01 expands it.
Once a Rust workspace exists, use:
- cargo fmt --all -- --check
- cargo clippy --workspace --all-targets --locked -- -D warnings
- cargo test --workspace --locked
- cargo build --release --locked

Choose and document feature combinations explicitly. Network/credential integration tests remain opt-in and must not leak secrets to forked PRs.
Linux checks may supplement domain testing; they do not satisfy Windows acceptance.
Run interactive graphics/accessibility checks on an actual Windows desktop, not merely a headless CI runner.

## Public beta gate

No unresolved data-loss or critical security defect.
All supported workflow/compatibility checks pass for the release commit.
Fresh installer/update verification matches the distributed artifact hash.
Known limitations, support matrix and benchmark environment are published.
Missing signing credentials or Windows evidence remains a visible blocker.
