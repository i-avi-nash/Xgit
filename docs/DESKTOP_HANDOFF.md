# Xgit desktop development handoff

Date: 2026-11-26
Repository: https://github.com/i-avi-nash/Xgit
Branch containing planning documents: main

## Goal and accepted direction

Build a fast, efficient native Windows Git workbench in Rust, comparable in scope to Fork/GitHub Desktop. Windows 11 x64 is the initial target. Local Git work must function offline without an Xgit account. This is a source-control application, not initially a full code IDE.

Use Git for Windows as the compatibility baseline, including complex mutations, network operations, hooks and signing. GPUI is the provisional native UI candidate, subject to Windows feasibility tests. Add gix acceleration only after profiling and compatibility verification. Prioritize incremental refresh, virtualized views, bounded caches, background workers and safe repository operations.

## Handoff state

The repository contains README, roadmap, architecture, testing strategy, status tracker, ten separate stage plans and a phase evidence template. All 30 phases remain planned. No Rust application, CI pipeline or measured Windows performance result exists yet. Documentation checks verified internal links and required phase sections; those checks are not application tests.

Read current repository files before starting; this handoff is a snapshot and later STATUS.md/evidence updates take precedence.

## Read in order

1. [README](../README.md)
2. [Current status](STATUS.md)
3. [Roadmap](ROADMAP.md)
4. [Architecture](ARCHITECTURE.md)
5. [Testing strategy](TESTING.md)
6. [Stage 00](stages/00-feasibility.md)
7. [Phase evidence template](templates/PHASE-EVIDENCE.md)

## First development task

Begin Stage 00, phase 00.1 on a focused branch such as stage-00/build-baseline:

1. Inspect current repository instructions and available Windows/Rust/Git tooling.
2. Introduce a minimal MSVC-targeted Rust workspace and a Windows CI build/test baseline.
3. Specify deterministic disposable repository fixtures and a repeatable performance harness; do not check large generated repositories into Git.
4. Record exact versions, fixture parameters and verification results.
5. Update STATUS.md and add docs/evidence/00.1.md. Mark unavailable Windows checks blocked, never passed using Linux-only results.
6. Continue to phase 00.2, the GPUI input/accessibility/rendering prototype, once prerequisite evidence is available.

Develop module by module. Each phase needs implementation, meaningful tests, independent verification and completion evidence. Do not mark an entire stage complete merely because code builds. Follow the stage plan and use reviewable phase/module PRs.

## Important constraints

- Keep Git work off the UI thread and reject stale background results.
- Serialize conflicting app mutations by shared Git directory, including linked worktrees; account for external Git operations.
- Never delete Git locks automatically or retry uncertain writes blindly.
- Verify exact index/worktree contents for selected-line staging.
- Reflog cannot recover arbitrary unstaged edits; protected discard requires its own recovery approach.
- Performance budgets in TESTING.md are targets, not measured claims.
- UI framework, dependency versions, product license and release signing setup still require decisions/evidence.
- Windows desktop verification is required for input, accessibility, graphics and actual performance claims.

## Suggested continuation message

Continue development of i-avi-nash/Xgit. Read docs/DESKTOP_HANDOFF.md and current docs/STATUS.md, then begin Stage 00 phase 00.1. Follow the staged plans module by module, record testing and Windows verification evidence, and update progress truthfully.
