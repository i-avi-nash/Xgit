# Architecture and decision register

Status: proposed baseline. Validate dependency versions and platform behavior in Stage 00.

## Decisions

| ID | Decision | State / revisit trigger |
|---|---|---|
| D01 | Windows 11 x64 first | Accepted product baseline; ARM64 needs separate validation |
| D02 | Rust application and native rendering | Accepted; no browser UI required |
| D03 | GPUI UI candidate | Provisional; Stage 00 input/accessibility/GPU/RDP gate |
| D04 | Git CLI correctness baseline | Accepted; pin/test supported distribution and versions |
| D05 | Optional gix read acceleration | Deferred until measured bottleneck and parity tests |
| D06 | One process application with background workers | Initial design; isolate workers only if evidence warrants |
| D07 | Local-first and offline local operations | Accepted; hosting providers optional |
| D08 | Bounded caches; Git remains authoritative | Accepted; cache schema is rebuildable |
| D09 | Conservative mutation serialization by common Git directory | Accepted; external Git still requires locks/revalidation |
| D10 | Product license and release signing provider | Open decisions; do not invent user preferences |

## Boundaries

| Module | Owns | Must not own |
|---|---|---|
| app | Lifecycle and dependency wiring | Git semantics in view callbacks |
| ui | Views, graph/diff rendering, input, accessibility | Blocking filesystem/network work |
| domain | Typed repository state, operation intents and errors | GUI toolkit or process handles |
| git_backend | Process runner, machine parsers, capabilities, optional gix adapter | User interaction policy |
| repo_service | Scheduling, generations, snapshots, watchers | Rendering widgets |
| cache | Bounded memory and rebuildable indexes | Authoritative refs/index/worktree |
| platform_windows | OS integration, credentials, process/window behavior | Hosting business rules |
| hosting | Provider APIs and scoped API authentication | Replacing local Git transport |
| test_support | Deterministic repositories and independent assertions | Production policy |

Do not create placeholder crates solely to satisfy this diagram; add boundaries as they acquire real responsibilities.

## Data and task flow

UI input produces a typed intent. The service validates current state, schedules work and publishes an immutable snapshot.
Each read carries repository identity, worktree identity, generation and selection identity.
Late results are discarded when those identities no longer match.
Write completion always triggers authoritative state reconciliation.

Reads are bounded and cancellable; writes use a conservative common-directory queue.
The app's queue cannot prevent terminal/IDE operations. Git locks, precondition checks and post-operation reconciliation are still required.
Do not hold a single application-wide lock across unrelated repositories.

## Git execution contract

- Invoke an explicit trusted executable with argument arrays; never concatenate a shell command.
- Use machine-readable/NUL-delimited outputs and preserve original path/content bytes where applicable.
- Separate untrusted path/ref data from options; use literal pathspec handling and supported input-file mechanisms for large lists.
- Consume both output streams without deadlock; bound retained diagnostics.
- Reuse cat-file for repeated object reads; avoid one subprocess per displayed row.
- Manage child processes and cancellation explicitly on Windows.
- Reads may cancel freely; a terminated mutation requires reconciliation, not an assumed rollback.
- Status errors must never be rendered as a clean working tree.
- Preserve Git configuration semantics; do not silently override global settings.
- Hooks, filters, helpers and signing programs require an explicit trust policy. Safe preview must not execute repository-configured tools.
- Unsupported repository capabilities use a verified CLI fallback or a clear error.
- Never assume Git object IDs always have 40 characters.

## Storage and privacy

Settings and bounded caches live under appropriate user-local application directories.
Secrets use OS-backed storage or existing Git credential helpers, not SQLite/settings/log files.
Any future SQLite index is disposable and versioned; deleting it must not affect repository data.
Discard backups are a distinct, user-visible local feature with retention, space/error handling and privacy implications.
Diagnostics are redacted and opt-in for sharing. No source files, diffs or secrets are uploaded by default.

## Performance model

Incremental invalidation, batched I/O, viewport virtualization, lazy diffs and backpressure come before alternative engines.
Immutable object caches use repository/object identity. Mutable diff caches include comparison parameters and generation.
Cache eviction and history truncation must preserve graph continuity and correct selected state.
Idle repositories should not continuously scan or repaint.

## Distribution

Develop against discovered Git first; evaluate a managed tested Git/GCM/LFS distribution for the public beta.
Maintain third-party notices and a dependency inventory. Product licensing remains a separate decision.
Signed releases and authenticated updates must be verified on Windows; no credentials belong in source control.

## Research references

These are starting references from the initial architecture research; recheck against chosen versions in Stage 00.

- [GPUI](https://gpui.rs/) and [upstream README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md)
- [Iced](https://github.com/iced-rs/iced)
- [Gitoxide capabilities](https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md)
- [git2 bindings](https://docs.rs/git2/latest/git2/)
- [Git status](https://git-scm.com/docs/git-status)
- [Git filesystem monitor](https://git-scm.com/docs/git-fsmonitor--daemon)
- [Git Credential Manager](https://github.com/git-ecosystem/git-credential-manager)
- [Rust for Windows](https://github.com/microsoft/windows-rs)
