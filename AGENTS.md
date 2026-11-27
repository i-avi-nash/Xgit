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
