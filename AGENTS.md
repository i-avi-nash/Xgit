# Xgit development instructions

Read `docs/STATUS.md` and the next incomplete phase in `docs/stages/` before coding.
Follow the phase evidence and Windows verification requirements. Push completed phases
to GitHub; a candidate branch may be pushed earlier to obtain required CI evidence.
Do not mark a phase complete until its documented gates have evidence.

## Model budget preference

The user requests efficient model selection for development and verification:

- Use the least expensive capable available model for each bounded subtask.
- Prefer `gpt-6-luna` for routine checks, evidence collection and narrow reviews;
  use `gpt-6-sol` for implementation needing stronger coding capability.
- The maximum authorized supervisor tier is `gpt-6-astra` at `medium` reasoning.
  Do not select a higher-cost model or higher reasoning level without user authorization.
- Delegate independent, useful work; avoid duplicate agents or overlapping writes.
- Model overrides require a fresh-context agent with a concise, self-contained task.
- If the current chat's model cannot be changed by available tools, do not claim it
  was changed. Apply this policy to selectable agents and let the app control the chat model.

## Development safety

Use disposable repositories for Git tests. Never remove locks or discard user work
automatically. Keep actual test failures and unavailable Windows checks visible.
Retain raw benchmark samples and distinguish fresh processes from cold OS caches.

## Code-first execution and orchestration

- Prioritize working Rust/GPUI features: roughly 70% implementation, 25% testing/debugging, 5% planning/documentation. These are guidelines, not gates.
- Inspect current changes and preserve user work. Do not repeat completed tasks or rewrite existing plans unnecessarily.
- Lead agent owns architecture, complex Git/concurrency decisions, integration and review. Delegate routine UI, utilities, bounded implementation, tests and inspection to lower-cost capable agents when supported.
- Parallelize independent tasks with explicit file ownership or isolated worktrees. Give agents concise context and acceptance criteria. Avoid duplicate work; escalate only when needed.
- Continue cohesive implementation without unnecessary approval pauses within available limits. Reserve capacity for integration and verification.
- Prioritize native shell, repository status, virtualized history/diffs, staging, commits, branches/remotes, conflicts and recovery according to dependencies.
- Never block the UI thread with Git operations. Coordinate mutations, parallelize safe reads, support safe cancellation, reject stale results, and use bounded caches and incremental refresh. Benchmark before replacing Git CLI with Gitoxide.
- Compile and test using disposable Git fixtures. Preserve existing verification gates and report actual failures and Windows verification limitations.
- Before ending, preserve and push authorized work and record concise status, blockers and the exact next task for cloud/desktop handoff.
