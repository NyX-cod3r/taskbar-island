# Assistant integration (Step 5) — progress

Re-read this file at the start of every task. Source of truth for the engine side:
`../windows-assistant/docs/ipc-contract.md` and `../windows-assistant/docs/decisions.md`
(read-only).

## 5.1 Worktree and branch (done)

- Read-only checks in `taskbar-island`: current branch **v0.13.4** (HEAD `13940f7`).
  The working tree had 10 **untracked** files under `docs/shelf-research/` (dated
  2026-11-22, old research notes; no modified tracked files) — STOPPED and asked per
  the brief; user said **proceed, leave them untouched**. They stay behind in the main
  checkout (untracked files are not carried into a worktree).
- Worktree created from the current branch:
  `D:\dynamic\taskbar-island-assistant-ui`, branch `feature/assistant` @ `13940f7`.
- Confirmed `git rev-parse --show-toplevel` → `D:/dynamic/taskbar-island-assistant-ui`;
  main checkout `taskbar-island` status unchanged (still only `?? docs/shelf-research/`).
- `docs/assistant-progress.md` (this file) and `docs/assistant-decisions.md` created.

Verified on this PC: branch, worktree path, main checkout untouched.

Next: 5.2 plumbing (feature flag, pipe worker, host launcher, ActivityKind::Assistant,
cfg rail geometry, state.rs priority + tests, fake engine).

## 5.2 Plumbing (done)

Two commits on `feature/assistant`:

1. `dee7486 feat(assistant): sixth rail button and pill priority behind the assistant feature`
   - `assistant = []` cargo feature (later extended, see below), `IconId::RailAssistant`
     (circle + wave, violet #B69CFF), 26 DIP buttons / 4 DIP gaps / 8 DIP inset so six
     fit the fixed card while `RAIL_HIT` stays 28.8 DIP and hits never overlap,
     `rank()` Assistant = 3 (Call 1, TimerFinishing 2, **Assistant 3**, Music 4,
     Timer 5, Shelf 6, Clipboard 7), `PillState::Assistant` at rank 2 with the
     ClipboardPop/Music/Idle renumber, `Enabled::allows` Assistant -> true, and the
     two rail-fit tests (five tiles unchanged behind the flag, six with it).
2. This commit: the pipe client (`src/activities/assistant.rs`) + `window.rs` wiring.
   - `Assistant::start(hwnd)` spawns one connect thread; the UI thread only ever
     `drain()`s a channel from the `WM_APP_ASSISTANT` (= `WM_APP + 56`) handler.
   - **Lazy connect**: the first assistant rail click (`activate_rail`) creates the
     connection; the engine is never started by launching the island. After
     "engine not found" / "disconnected" the field is cleared, so the next click
     retries.
   - `connect()` tries the pipe first (an engine may already be up), then launches
     the host (`Assistant.Host.exe`, `--parent-pid <island pid>`, `CREATE_NO_WINDOW`),
     then retries every second. No host path anywhere -> immediate `EngineNotFound`.
   - Handshake: read the engine's `ready` **before** the first write, then send
     `hello`; only after that does the writer thread start.
   - **Two threads per connection** (reader blocking in `ReadFile`, writer draining a
     second mpsc) because one thread cannot wait on both; the `HANDLE` + its two
     completion events live in an `Arc<Pipe>` closed by whichever thread finishes
     last.
   - **Overlapped I/O** (`FILE_FLAG_OVERLAPPED`, one manual-reset event per
     direction): a *synchronous* handle serializes `ReadFile` and `WriteFile`, which
     deadlocks a reader/writer pair - measured, and pinned by
     `synchronous_pipe_io_serializes_read_and_write`. See decisions.
   - Every engine -> client message parses (`ready`, `state`, `say`, `done`, `error`,
     `choose`, `confirm.request`, `history`); unknown types, bad JSON and over-long
     lines are dropped, never fatal. Island -> engine lines carry the contract's
     field names (`type` first, then `v`), including the card's `submit`/`undo`/
     `history.*`/`settings.set` built in 5.5.
   - Fake engine in `#[cfg(test)]`: a real `CreateNamedPipeW` server on
     `\\.\pipe\DynamicAssistant.test.<pid>.<n>` that greps, records the handshake
     and the `submit`, and reports one pill state - so the full client (connect ->
     greet -> read -> write -> disconnect) runs in the suite.
   - `json.rs` gained a compact single-line writer (`to_string` / `write_compact`):
     the pretty writer emits newlines, and the contract wants one message per line.
   - `Cargo.toml`: `assistant = ["windows/Win32_System_IO",
     "windows/Win32_System_Pipes"]` - `ReadFile`/`WriteFile` name `OVERLAPPED` and
     the test server creates a named pipe. Gated by the feature, so the default
     build gains no Windows API surface; neither is networking (the offline audit's
     denied list is untouched).

Gates (all run in this worktree with the WinLibs `mingw64\bin` PATH prefix that
`tools/build.ps1` uses):

- `cargo test` **371 passed / 0 failed / 2 ignored** (3 runs green; one run hit the
  pre-existing `STATUS_ACCESS_VIOLATION` flake documented in AGENTS.md for the
  default build, which compiles no assistant code).
- `cargo test --features assistant` **378 passed / 0 failed / 2 ignored**.
- `cargo clippy --all-targets -- -D warnings` clean in **both** configs.
- `cargo fmt --all --check` clean.
- Offline audit: `offline::tests` **3/3** (no network crate, no networking feature,
  no denied string anywhere in `src` including comments).

Verified on this PC: the compile/test/clippy/fmt/audit gates above.
Not run here: the island launched with the feature (rail screenshot, live pipe to
the real `Assistant.Host.exe`, idle CPU/RAM) - that is 5.4/5.6 work.

## 5.3 Typed input — DECISION GATE (waiting for the owner)

Options A/B/C written up in `docs/assistant-input-options.md`; recommendation is
**A** — extend the already-shipped scoped `WH_KEYBOARD_LL` hook (consume keys only
while the input row is armed), `ToUnicodeEx` + `GetKeyboardState` for the text,
self-drawn caret, no IME, keys never logged or stored outside the field's buffer.
A keeps the flyout `WS_EX_NOACTIVATE`, so focus/z-order/auto-close stay untouched.
Gated: no input code is written until the owner answers.

## 5.4 Pill states (pending)

## 5.5 Assistant card and history (pending)

## 5.6 Verification (pending)
