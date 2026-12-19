# Assistant integration (Step 5) — decisions

Proposed AGENTS.md clarifications also go here (never edit AGENTS.md directly).

## Scope

- Everything assistant-related sits behind `#[cfg(feature = "assistant")]`; the default
  build must be byte-for-byte the same behaviour, rail geometry and tests as today.
- The island is a **thin client**: it draws, sends what the user typed and shows what
  the engine reports. No assistant logic, no engine history database access — history
  only via the pipe (`history.get` etc.).
- Engine contract source of truth: `../windows-assistant/docs/ipc-contract.md`
  (read-only from here). Contract change requests → `docs/assistant-contract-requests.md`.

## Decided

- **Worktree:** `feature/assistant` created from the current branch `v0.13.4`
  (not master). Main checkout untouched; its untracked `docs/shelf-research/` files
  were left exactly as they were (user decision, 2026-12-19).
- **Pipe transport:** named pipe `\\.\pipe\DynamicAssistant.v1` via `CreateFileW` +
  `ReadFile`/`WriteFile` on a worker thread (windows-rs, no new crates). The island
  reads the engine's `ready` line before its first write (contract handshake).
  *Proposed AGENTS.md wording (not applied):* "A local named pipe to a process on the
  same machine under the current user is not a network call; it uses CreateFileW on a
  `\\.\pipe\` name, never sockets or WinHTTP."

## Pending

- **Rail geometry for the sixth button** (5.2, from the brief's finding 1): pending
  before/after screenshots — gate the user if the screenshot looks wrong.
- **Priority rule** (5.2): user-started assistant interaction (listening/thinking/
  working/done) outranks music and timer but NOT an incoming call; releases the pill
  at idle. Unit tests to be written with the feature on.
- **Typed input** (5.3): options A/B/C comparison in `docs/assistant-input-options.md`;
  brief suggests A (low-level hook + self-drawn caret, IME not supported). GATE — user
  must answer before the text field is built.
- **Rim light** (5.4): Direct2D has no conic gradient; plan is a rotating gradient
  brush on a stroked rounded rectangle. If it looks cheap, drop it and keep only the
  icon wave. Record the final choice and screenshot here after 5.4.
