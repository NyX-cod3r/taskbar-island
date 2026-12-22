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
- **Rail geometry (5.1/5.2):** six buttons did not fit as drawn (204.8 DIP against
  184 available), so the feature build re-pitches the stack to 26 DIP buttons, 4 DIP
  gaps, 8 DIP inset (pitch 30, six end at 184). The hit target stays `RAIL_HIT` =
  28.8 DIP and, because 28.8 <= 30, hits never overlap. Unit-tested
  (`rail_fits_six_tiles_with_the_assistant`); the five-button default is untouched.
  Before/after screenshots still owed (5.4/5.6).
- **Priority (5.2):** `rank()` Assistant = 3; `PillState::Assistant` sits at rank 2
  with TimerAlert -> 3, ClipboardPop -> 4, Music -> 5, Idle -> 6. The assistant
  releases the pill at idle and always loses to an incoming call.
- **Two threads per connection (5.2):** one thread cannot block in `ReadFile` and in
  `recv()` at the same time without polling, so the reader owns the pipe reads and
  posts `WM_APP_ASSISTANT` (= `WM_APP + 56`, verified free), while a writer thread
  drains a second mpsc. The `HANDLE` (plus its two completion events) sits in an
  `Arc<Pipe>` closed by whichever thread finishes last - never under a blocking call,
  so no `CancelIoEx` is needed: a writer failure means the server is gone, and the
  reader then unblocks with a broken pipe.
- **Overlapped I/O, not synchronous (5.2):** measured on this PC, a synchronous
  (non-`FILE_FLAG_OVERLAPPED`) named-pipe handle **serializes** `ReadFile` and
  `WriteFile` - a writer cannot get a 5-byte line out while a reader is pending, so
  the reader/writer pair deadlocks (the engine waits for our line, we wait for the
  engine's). The client therefore opens with `FILE_FLAG_OVERLAPPED` and keeps one
  manual-reset event per direction, which only its own thread waits on. Pinned by the
  test `synchronous_pipe_io_serializes_read_and_write`.
- **Lazy connect (5.2):** the engine starts on the **first assistant rail click**,
  never at island startup, so idle CPU/RAM stay exactly as measured today. A failed
  attempt clears the connection, which is what makes the "engine not found" state's
  retry a plain click.
- **Host resolution (5.2):** `assistantHost` in `settings.json` (repo camelCase
  convention) -> `TASKBAR_ISLAND_ASSISTANT_HOST` -> `Assistant.Host.exe` beside the
  island exe (the contract's host name, `docs/ipc-contract.md` §Host). The host is
  launched with `--parent-pid <island pid>` and `CREATE_NO_WINDOW`; a second instance
  exiting 2 ("already running") is fine, because the engine we wanted is then up.
  No host path anywhere -> immediate `EngineNotFound`, no wasted backoff.
- **`json.rs` extended (5.2):** added a compact single-line writer (`to_string` /
  `write_compact`). The existing pretty writer emits newlines and the contract wants
  exactly one JSON object per line, so this is an extension of the repo's own JSON
  code, not a new crate.
- **`Cargo.toml` (5.2):** `assistant = ["windows/Win32_System_IO",
  "windows/Win32_System_Pipes"]` - `ReadFile`/`WriteFile` take an `OVERLAPPED`
  pointer and the test-only fake engine serves a named pipe. Both are gated behind
  the feature, so the default build's Windows API surface is unchanged, and neither
  is on the offline audit's denied list.
- **Typed input = Option A (5.3, owner-approved with seven conditions):** the
  scoped `WH_KEYBOARD_LL` hook already installed while a card is open now
  *consumes* keys, but only while the input row is armed. Conditions, and how
  each is met:
  1. **The hook does no work.** `low_level_keyboard_proc` only folds the key
     into two `AtomicU8` bits, runs the pure `classify()`, posts one
     `WM_APP_INPUT_KEY` (= `WM_APP + 59`, verified free) and returns `LRESULT(1)`.
     Translation (`ToUnicodeEx`), the edit, the paste and the `submit` all happen
     on the UI thread in `Surface::handle_input_key`.
  2. **Disarm rules** live in `assistant_input::Arming` as pure functions over an
     injected `Instant` — Esc, card close, focus/owner change and 30 s idle
     (`INPUT_IDLE_DISARM`) — each covered by a unit test. The UI thread re-checks
     the deadline in the timer handler instead of trusting the one-shot.
  3. **Only claimed keys are consumed.** `classify` returns `Char` / `Edit` /
     `Paste` (Ctrl+V) / select-all (Ctrl+A) / `Submit` (Enter) / `Disarm` (Esc)
     for plain typing; Ctrl/Alt/Win combinations pass through to the app behind
     the taskbar except Ctrl+V and Ctrl+A.
  4. **Dead keys and AltGr**: text comes from `ToUnicodeEx` with a 256-byte state
     array built from the hook's own modifier/toggle bits and the layout of the
     window that currently has focus. Nothing is injected, so the foreground
     app's keyboard state is untouched; a dead key returns `<= 0` and Windows
     keeps it in this thread's state so the next key composes.
  5. **Keys are never logged or stored.** No key, character or buffer content is
     ever written to the log; the only copy that leaves the island is the
     `submit {text, source:"typed"}` line.
  6. **UIA value pattern**: deferred as a written follow-up in
     `assistant-progress.md` (the owner's condition allows either) — see the
     5.3 "Follow-up" note for the design.
  7. **The field is behind `assistant_input::TextInput`** (`BufferedInput` is the
     only implementation today), so a real `EDIT` control can replace it without
     touching the hook, the timers or the card.
- **Arming rule (5.3):** only a **click into the input row** arms the hook
  (`Element::AssistantInput` in the `WM_LBUTTONUP` match). A card opened for
  reading never eats a keystroke. Disarm also happens on rail switch-away, card
  close (`begin_close_flyout`/`finish_close_flyout`), `WM_APP_FOREGROUND`,
  Esc and the 30 s idle one-shot.
- **Hook state is three statics (5.3):** `HOOK_INPUT_HWND` (0 = forward
  everything, exactly the pre-5.3 behaviour), `HOOK_INPUT_MODS` and
  `HOOK_INPUT_TOGGLES`. Modifier/toggle bits are seeded from
  `GetAsyncKeyState`/`GetKeyboardState` when the row arms (Shift may already be
  down) and kept current by the hook, which sees every key transition. The three
  fields travel to the UI thread packed in one word (`pack_key`: mods bits 0..4,
  toggles 5..7, scancode 8..23) so the classifier sees the exact snapshot the
  hook saw; the top byte is left free.
- **Two new timer ids (5.3):** 23 = 30 s idle one-shot, 24 = 800 ms caret blink,
  both created only while the row is armed and killed on disarm, so an idle card
  still costs 0 % CPU. The 30 s value is read from
  `assistant_input::INPUT_IDLE_DISARM`, the disarm rule's own tested constant.
- **The card draws its own header (5.3):** `draw_flyout` has no generic header
  shell (each card owns its top), so `draw_assistant_card` draws the title and
  the `On this PC` scope note itself, then the input row: plate tinted while
  armed, placeholder `Ask your PC`, selection tint, and a 1.4 DIP caret that
  blinks at 800 ms only while armed.
- **Pill states (5.4):** one pure `assistant::PillSpec` decides the picture,
  so the card's pill and the override can never disagree. Rest (`None` or
  `Idle`) = "Ask your PC" and **no claim** on the pill; `Listening`/
  `Thinking`/`Working` = the value word plus a travelling wave and a claim;
  `Done` = green check (`ASSIST_DONE_GREEN`, the shell's own success green);
  `Error` = amber `ASSIST_ERROR_AMBER` "Failed". Claiming goes through the
  existing `PillState::Assistant` (rank 2), so a call or a finished timer
  still interrupts it and it still beats clipboard/music.
- **The wave belongs to the drawn pill (5.4):** `wave_animating`/`pill_wave`
  read `drawn_pill_kind()` (override first, card second), because the
  assistant's pill can be on screen while another card is open. The music and
  timer arms keep their old card-keyed behaviour, so the default build's
  wave is byte-identical. The 80 ms tick lives only while a wave is drawn and
  is killed the moment the engine goes idle (0 % CPU at rest).
- **Rim light (5.4): dropped.** Direct2D has no conic gradient, the design
  marks it optional, and at 50 DIP of pill height a rotating gradient brush
  on a stroked rounded rectangle is the kind of thing that reads as cheap.
  The wave and the check already carry the state. Revisit only if the owner
  asks; the screenshot of the final pill is still owed with 5.6.
- **Lazy connect covers the pill too (5.4):** `ensure_assistant_connected()`
  runs on the rail click and on a click of the assistant's own pill (which
  pins without `activate_rail`). It is deliberately **not** called from
  `refresh`: a `Disconnected`/`EngineNotFound` batch drops the connection and
  a background re-resolve must not immediately restart it, or a broken host
  would reconnect forever. The retry stays a user click.
- **A submit with no connection keeps its line (5.4):** Enter with the engine
  unreachable logs the reason (never the text) and leaves the buffer alone,
  so the retry does not eat what was typed.
- **The mic and the chips are drawn but disabled (5.5):** the mock shows a
  violet mic button and two suggestion chips; voice input and screen search
  do not exist yet, so both take no press, report `element_enabled = false`
  to UI Automation (an honest disabled control beats a button that silently
  does nothing) and explain themselves in a tooltip only. The All-history
  toggle and the row buttons are live.
- **Row action is Undo-or-Again, never Open (5.5):** `row_action` returns
  `Undo` iff the row's id equals the live `done.undo` handle (so the engine
  can never answer `not_undoable`), otherwise `Again` — a re-submit of the
  same sentence as `source:"typed"`. `Open`/`View` would need a `path` the
  wire format does not carry; if that is ever wanted it goes through
  `docs/assistant-contract-requests.md` first, not a guess.
- **Timestamps are converted to this machine's clock (5.5):** the engine's
  UTC `u` stamp is formatted with `SystemTimeToTzSpecificLocalTime`; any
  parse or conversion failure renders an honest `--:--` rather than a wrong
  time. The local clock is the right one because the row sits next to the
  system tray, which already shows local time.
- **History is requested only when someone is looking (5.5):** `history.get`
  goes out from the card's open paths (assistant section shown,
  `Event::Ready`) and after `Done`/`Error` *while the card is open* — never
  on a timer, never from a background refresh. The reply is stored on the
  surface, so the content crossfade rebuild can repaint it without asking
  again.
- **`tip_candidate` needed its own assistant arm (5.5):** folding the
  assistant elements into the shared arm compiled but broke the default
  build (that arm is not cfg-gated there); the whitelist now has a
  `#[cfg(feature = "assistant")]` arm of its own covering input, mic, chips,
  All-history and row buttons. Found by the default-build gate, pinned by it.
- **The wheel scrolls the rows only when they overflow (5.5):** the
  assistant branch runs first in `wheel()` and claims the notch only with
  the pointer inside the rows rect *and* `max_scroll > 0`; otherwise the
  open card keeps its standing rule (no activity switching while open).
  Rows at rest never move, so a two-row list behaves exactly like the
  pre-5.5 card.
- **A failed turn refreshes the rows too (5.5):** found in the live run —
  `Event::Error` re-requests history while the card is open, same as `Done`,
  because the engine logs the failed command with its amber result line. The
  driver's log shows `assistant.state: error` immediately followed by the
  fresh `assistant.history:` reply.

## Pending

- **Live UIA dump of the card's new elements** (5.5): names/enabled derive
  from the hit map and `tip_text` and are unit-covered, but no Inspect
  session has read the mic/chips as disabled or the rows as buttons — owed
  with 5.6 if the owner wants the evidence.
- **`install-smoke.ps1` for the 5.5 change** (5.6): **done** — 10/10 after
  the `/NOUPDATE` fix (GitHub serves 0.13.5 > the bundled 0.13.4, so
  Setup's self-update was installing the published payload over the build
  under test; the harness now pins the check to this tree). Note for the
  owner: the local main checkout is still 0.13.4 while `releases/latest`
  serves 0.13.5 — the release came from somewhere ahead of this repo.
- **Rail before/after screenshots + idle CPU/RAM both builds** (5.1/5.4):
  **done** — `target\soak\assistant-5.4\before` vs `after` (6 buttons in the
  after set, card geometry byte-identical), default 0 ms/10 s + 80.5 MB WS,
  feature ≈0–3 ms/s + 90.8 MB WS with no steady tick. The 5.4 wave/check
  debt is **also paid now**: `target\soak\assistant-5.5\06-pill-wave.png`
  (Working + wave mid-turn) and `12-failed-turn.png` / `04-all-history.png`
  (green Done check).
