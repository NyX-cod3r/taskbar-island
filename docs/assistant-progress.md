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

## 5.3 Typed input (done)

Owner answered the gate: **Option A approved with seven conditions**
(`docs/assistant-input-options.md`); each condition and how it is met is
recorded in `docs/assistant-decisions.md` under "Typed input = Option A".

What landed:

- `src/activities/assistant_input.rs` (new, all `#[cfg(feature = "assistant")]`):
  the `TextInput` interface + `BufferedInput` (char-boundary safe edits),
  `Edit`/`Intent`/`classify`, `Modifiers` + `pack_key`/`unpack_key` for the
  hook snapshot, `sanitize_paste`, `Arming` + `DisarmReason` (the four disarm
  rules as pure functions over an injected `Instant`), and
  `key_state`/`toggles_from` for `ToUnicodeEx`.
- `window.rs`: the low-level hook now consumes what `classify` claims while
  `HOOK_INPUT_HWND` is set (it only classifies and posts `WM_APP_INPUT_KEY`);
  `Surface::handle_input_key` does the translation and the edit on the UI
  thread; arm on click into the row, disarm on Esc / card close /
  `WM_APP_FOREGROUND` / rail switch-away / 30 s idle; two cfg-gated timers
  (23 idle, 24 caret blink) that exist only while armed.
- `render.rs`: `draw_assistant_card` — its own header (`Assistant` +
  `On this PC`), the input row with placeholder/selection/caret, and the
  `Element::AssistantInput` hit rect.
- `clipboard::capture::read_text` is now `pub(crate)` so Ctrl+V uses the same
  reader the clipboard activity does.

Gates (this worktree, WinLibs `mingw64\bin` PATH prefix):

- `cargo test` **371 passed / 0 failed / 2 ignored** — unchanged from 5.2, so
  the default build is untouched.
- `cargo test --features assistant` **393 passed / 0 failed / 2 ignored**
  (+15 assistant_input tests).
- `cargo clippy --all-targets -- -D warnings` clean in **both** configs.
- `cargo fmt --all --check` clean.
- Offline audit: `offline::tests` **3/3** (the hook, `ToUnicodeEx` and the
  pipe are not on the denied list; no `http://`/`https://` anywhere in `src`).

Verified on this PC: the compile/test/clippy/fmt/audit gates above.
Not run here: typing into the real card against the real engine, the caret
animation, the 30 s idle disarm on screen, IME/dead-key feel on a non-US
layout, and UIA exposure — all 5.6 work.

### Follow-up — UIA value pattern (owner condition 6)

Condition 6 asked for the input's text/caret through `uia.rs`'s value pattern,
or this write-up. Deferred, with the design, because the island's provider is a
**snapshot** (`Shared { nodes }` built fresh on every `WM_GETOBJECT`) with no
back-channel to `Surface`, which owns the field:

- `A11yNode` gains `value: Option<String>`; `a11y_nodes()` fills it from the
  assistant body when `Element::AssistantInput` is in the hit map (text and
  caret index are already in `AssistantBody`, so no new reads are needed).
- `IslandProvider` implements `IValueProvider` (`Get_Value` returns the node's
  value, `get_IsReadOnly` returns `false`) and `GetPatternProvider` returns it
  for that node's `UIA_ValuePatternId`; the node's control type becomes
  `UIA_EditControlTypeId` instead of `UIA_ButtonControlTypeId`.
- `SetValue` runs on UIA's thread, so it must post a new `WM_APP` message
  carrying an owned `String` (boxed and reconstructed in the handler, freed on
  the same path) and the handler re-runs `sync_assistant_view()`. The caret
  itself is not part of `ValuePattern`; exposing it needs `TextPattern`
  (`GetSelection`/`GetCaretRange`), which is a larger follow-up of its own.
- Why not now: it needs a new message-with-payload lifetime contract and a
  second snapshot field, on top of an already large 5.3 slice. The text is
  already reachable by any screen reader through the row's **name** (the same
  string the tooltip shows), so nothing is hidden today — only not settable.

## 5.4 Pill states (pending)

## 5.4 Pill states (code done; live checks owed)

What landed:

- `assistant::PillSpec` + `EngineState::pill_spec()` / `pill_spec_of(None)`:
  one pure function maps every engine state to the pill's picture — rest
  ("Ask your PC", claims nothing), `Listening`/`Thinking`/`Working` (wave +
  claim), `Done` (green check + claim), `Error` (amber "Failed" + claim).
  `None` (no connection) and `Idle` are the same rest state, so an idle
  engine can never steal the pill from music. Pinned by
  `pill_spec_covers_every_engine_state`.
- `window.rs`: `Surface::assistant_state` is updated from `Event::State`,
  `Event::Done`, `Event::Error` and cleared on disconnect; one `refresh` +
  `sync_tick_timer` per changed batch. `sync_pill_override` pushes
  `PillState::Assistant` only when the spec says `claims`, `pill_for` builds
  it through `Surface::assistant_pill`, and `show_assistant` uses the same
  builder, so card and override cannot drift. `wave_animating` and
  `pill_wave` key off the **drawn** pill (`drawn_pill_kind`), so the wave
  belongs to whichever pill is on screen; the 80 ms tick dies with the wave.
- `render.rs`: `wavy` now includes `IconId::RailAssistant`, so the assistant
  reuses the music/timer wave (same baseline on the tile's bottom edge).
- Lazy connect extended: `ensure_assistant_connected()` is called from the
  rail click **and** from a click on the assistant's own pill (which pins
  without going through the rail). It is never called from `refresh`, so a
  dead engine stays dead until the user asks again.
- `submit_assistant_input` keeps the typed line when there is no connection
  (it only logs the reason, never the text).

Gates (this worktree, WinLibs PATH prefix):

- `cargo test` **371 passed / 0 failed / 2 ignored** — unchanged.
- `cargo test --features assistant` **394 passed / 0 failed / 2 ignored** (+1).
- `cargo clippy --all-targets -- -D warnings` clean in **both** configs.
- `cargo fmt --all --check` clean; offline audit `offline::tests` **3/3**.

**Rim light: not implemented.** The design marks it optional and the wave +
check already carry the state; a rotating gradient brush on a stroked rounded
rectangle risks looking cheap at 50 DIP of pill height, and the brief allows
dropping it. Recorded as the final 5.4 choice — say the word and it goes in.

Verified on this PC: the compile/test/clippy/fmt/audit gates above, plus the
first live pass with the feature release build launched from this worktree:

- **Rail screenshots**: `target\soak\assistant-5.4\before\` (installed default
  build, 5 buttons) and `...\after\` (feature build, 6 — the assistant glyph
  sits sixth) via `tools\tests\ui-smoke.ps1`, 13 shots each. Card geometry
  identical between the two runs (same 690x437 at (1064,798) for every card),
  so the default build's geometry did not move. `05-timer-dark.png` in each
  folder is the comparison pair.
- **Idle CPU/RAM, settled**: default build **0 ms / 10 s**, WS 80.5 MB,
  private 56.4 MB; feature build **15.6–62.5 ms / 20 s** (≈0–3 ms/s, WS
  90.8 MB, private 65.4 MB) — no steady tick (a stuck 80 ms timer would read
  ~250 ms / 20 s), the variation tracks background shell events.
  **Not run here**: the wave/green check seen on a real turn (needs a live
  engine), which is owed with 5.6.

## 5.5 Assistant card and history (pending)

## 5.6 Verification (pending)
