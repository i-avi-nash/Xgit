# Testing, verification and performance strategy

Status: phase 00.1 fixture tests and Git CLI measurement harness exist; application
testing and acceptance budgets remain planned. See [harness usage](BENCHMARKS.md)
and [00.1 evidence](evidence/00.1.md).

## Phase 00.2 Windows UI verification runbook

Run this on a Windows 11 x64 desktop using the exact prototype commit. From the
repository root, build the two feature-gated binaries and run them separately. The
history/diff prototype contains fixed 100,000-row lists; it takes no fixture or row-count
arguments. The IME probe is a separate single-line input surface. Run the build first,
then launch the release binaries. Keep each result tied to its commit.

```powershell
cargo build --release --locked --features ui-feasibility --bins
cargo run --release --locked --features ui-feasibility --bin xgit-ui-feasibility
cargo run --release --locked --features ui-feasibility --bin xgit-ime-feasibility
```

Candidate dependency is exactly `gpui = 0.2.2`, sourced from revision
`69e2130295c2649963eb639fc70b4f2ee8ea1624`; verify the lockfile and tested commit.
By user direction on 2026-11-29, Narrator and high-contrast accessibility checks are
deferred and do not block this phase. Source review found no AccessKit/UIA integration
in this GPUI revision; record that as a deferred limitation. Do not mark the skipped
checks passed.

The Windows CI job builds both binaries but does not launch GUI windows. Linux checks
are supplemental compile/test evidence only; they do not verify Windows rendering,
input, IME, displays, graphics, or RDP behavior.

### Record the machine and artifacts

In PowerShell, capture the machine facts below with the result bundle. Redact usernames
or machine names if needed, but retain Windows build, architecture, GPU model/driver,
and display scale. Store recordings and raw traces under a dated directory such as
`docs/evidence/artifacts/00.2/<machine>/<date>/` and link them from the evidence file.

```powershell
Get-ComputerInfo | Select-Object WindowsProductName, WindowsVersion, OsBuildNumber, OsArchitecture
Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores
Get-CimInstance Win32_ComputerSystem | Select-Object TotalPhysicalMemory
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, AdapterRAM
rustc --version --verbose
git --version
```

Record display model/resolution, scale percentage, power mode, whether local or RDP,
prototype commit, build profile, and any background load. Both history and diff lists
contain 100,000 deterministic synthetic rows computed from row indices; no external
fixture or seed is used. The lists use GPUI `uniform_list`; press Ctrl+Shift+M to dump
render and visible-item diagnostic counts. Confirm the visible-item counts remain bounded
as you scroll. These counts are diagnostic evidence, not proof of presented frames.

### Input verification

For each case, record steps, expected and observed result, pass/fail, and a short video
or screenshot where visual behavior matters.

1. **History keyboard navigation:** focus the prototype and use Up/Down, Home, and End.
   Verify that the selected row and viewport follow the key, including at the first/last
   row. This prototype does not expose a full tab-order workbench.
2. **Row click and copy:** click a history row, then Ctrl+C and paste into Notepad;
   verify the whole selected history entry. Click a diff row, Ctrl+C, and verify the
   whole old/new diff row is copied. Text-range selection inside the diff is not
   implemented by this surface.
3. **Unicode/IME probe:** launch `xgit-ime-feasibility` separately. Test pointer and
   keyboard text selection, copy/paste, accented text, CJK and emoji. With a Windows
   IME, compose, change candidates, commit, and cancel composition. Verify composition
   is not prematurely committed, dropped, duplicated, or mis-mapped across UTF-16 text.
4. **Narrator and high contrast:** deferred by user direction on 2026-11-29. Do not run
   these checks for this phase; record them as Deferred, not Passed or Failed. GPUI
   0.2.2's lack of reviewed AccessKit/UIA integration remains a known limitation.

### Display and graphics matrix

Test each scale independently at 100%, 150%, and 200%. On a multi-monitor system, test
moving the live window from one monitor to another with different scale factors, resize
after moving, and re-check text clipping, hit targets, focus, and pointer alignment.
Record both displays' resolution and scale. On an Intel integrated GPU machine, record
adapter and driver, then exercise initial load, scroll, selection, resize, and redraw.
Repeat launch, scroll, resize, minimize/restore, and copy in a Remote Desktop session;
record client/server display settings and whether GPU acceleration is enabled. Mark any
unavailable matrix row Blocked with reason, never Passed by inference.

### Frames, idle redraws, and memory

Capture repeated scroll/selection actions and an idle window (at least 30 seconds after
settling). Record sample count, warmup, p50/p95 presented-frame interval or frame
latency, and presented redraw count during idle. Preserve a timestamped screen recording
to correlate visible stalls with the trace; include dropped/missed presentation data when
available. The app's render-entry trace is not a presentation measurement.

To collect render-entry diagnostics, set `XGIT_UI_TRACE=1` before launching the history
prototype. It logs render-entry index, elapsed milliseconds since the previous render
entry, and previous visible-item counts to stderr. For example:

```powershell
$env:XGIT_UI_TRACE = '1'
cargo run --release --locked --features ui-feasibility --bin xgit-ui-feasibility 2> docs/evidence/artifacts/00.2/render-entry.csv
```

The resulting records are diagnostic only: render-entry gaps do not measure CPU callback
duration, GPU presentation, visible frame rate, or frame latency. Press Ctrl+Shift+M in
the app to dump render and visible-item counts.

Capture process working set and GPU memory in the same scenario, including the idle
window and the 100,000-row view. Windows Performance Recorder/Analyzer GPU activity
and memory providers may be used where supported; record the exact profile/providers,
adapter, capture duration, and tool version. Otherwise use an equivalent Windows tool
and document its counters. Retain raw ETL/CSV and summarize peak and steady-state
working set and GPU memory. Compare runs only when build, fixture, machine, display,
and capture method match.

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
| UI/manual | Keyboard/IME, diff selection, graph interaction, workflows and error recovery; Narrator/high-contrast deferred in phase 00.2 |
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
Run interactive graphics and input checks on an actual Windows desktop, not merely a headless CI runner. Narrator and high-contrast accessibility checks are deferred for phase 00.2 by user direction.

## Public beta gate

No unresolved data-loss or critical security defect.
All supported workflow/compatibility checks pass for the release commit.
Fresh installer/update verification matches the distributed artifact hash.
Known limitations, support matrix and benchmark environment are published.
Missing signing credentials or Windows evidence remains a visible blocker.
