# Xgit

A fast, efficient, Windows-first native Git workbench built with Rust.

## Project state

Phase 00.1 is in progress: an MSVC Rust workspace, Windows CI workflow and offline
repository fixture/benchmark scripts are implemented. Smoke and small fixtures were
verified locally on Windows 11. Rust build checks pass; hosted CI verification is pending;
there is no native application UI yet. See [current evidence](docs/evidence/00.1.md).

## Product direction

- Windows 11 x64 is the initial release target; ARM64 is a later independently verified target.
- Native Rust UI and application core. GPUI is provisional until Stage 00 proves input, accessibility, rendering and performance requirements.
- Git for Windows is the correctness baseline for repository operations; gix acceleration is optional and evidence-driven.
- Local-first, usable offline, no mandatory Xgit account or backend service for local Git work.
- Focus on source control, not a full programming IDE.
- Prioritize data preservation, Git compatibility and responsive interaction together.

## Start here

1. [Roadmap and execution order](docs/ROADMAP.md)
2. [Architecture and decisions](docs/ARCHITECTURE.md)
3. [Testing and performance strategy](docs/TESTING.md)
4. [Current status and next work](docs/STATUS.md)
5. [Stage 00: feasibility](docs/stages/00-feasibility.md)

Every stage has its own phased module plan, development tasks, testing, verification and exit gate.
Complete phases in order and record evidence using the [phase evidence template](docs/templates/PHASE-EVIDENCE.md).

## Development workflow

Use a focused branch and PR for each phase or cohesive module. Read the relevant stage plan before implementation.
Keep each module testable and update status only after checking evidence. Do not implement the entire backlog in one change.
See [build and benchmark commands](docs/BENCHMARKS.md). The current Rust executable
is a build-baseline entry point, not the planned Git workbench.

Product licensing and distribution policy remain undecided. Do not infer the application's license from dependency licenses.
