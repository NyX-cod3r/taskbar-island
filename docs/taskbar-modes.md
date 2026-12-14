# Taskbar embedding

**v0.13.1: the pill always embeds.** The island's pill is a `WS_CHILD` window
re-parented into `Shell_TrayWnd` (§7 Stage A), so it lives inside the taskbar's own
child list, hides and shows with the bar, never fights the taskbar for z-order, and needs
no separate top-level window at rest. There is no setting, menu row or detector that can
change that — see `docs/compat.md` for the owner's decision and what was removed.

The embedded child is created once at startup and healed by the 2 s z-order guard (a
dead pill after an Explorer restart is re-embedded on `TaskbarCreated`, a live one is
only re-raised when a taskbar sibling sits above it). If the taskbar refuses the embed
(`SetParent`/`SetWindowPos` sequence fails), `EMBED_REFUSED` latches for the session and
the app falls back to the **separate** top-level pill — the card window draws the pill
itself exactly as before Stage A — logging `pill.embed: refused`; a fresh Explorer
(`TaskbarCreated`) clears the latch and retries. The card/flyout itself is and remains a
separate top-level popup in both arrangements.

## History: modes (v0.12.0 → removed in v0.13.1)

v0.12.0 added a **`Taskbar mode`** choice (Auto / Always embedded / Always separate)
with **safe mode** under another taskbar tool: detection ran at launch (ToolHelp process
+ Explorer module snapshot) and later via a WMI process-creation event — no polling —
and in **Auto** a detected tool dropped the pill out of the bar and raised one tray
notice per process, because embedding into a bar another tool has re-styled is the
configuration that produced Event Viewer 1000/1002 plus a WER CrashDump.

The owner reported the resulting non-embedding under TranslucentTB as a bug for
v0.13.1 — *"keep it always no need of options at all"* — so the choice, the setting, the
detection and the notice are all gone; only the `EMBED_REFUSED` failure path above
survives. Evidence and the look test: `docs/compat.md`.

## Edges (§2 top/bottom, §3 left/right)

The edge comes from `SHAppBarMessage(ABM_GETTASKBARPOS)` with a rect fallback, re-read
on `LOCATIONCHANGE` / `WM_SETTINGCHANGE` / `TaskbarCreated` / display-DPI change, each
debounced 150 ms (`design::EDGE_DEBOUNCE_MS`, `EDGE_DEBOUNCE_TIMER_ID`), so one taskbar
move — a storm of `LOCATIONCHANGE`s — flips the island exactly once
(`anchor::edge_pending` / `edge_commit`). Real thickness is used everywhere.

* **Bottom** — v0.11's behavior, unchanged: pill in the bar, flyout 12 DIP above the
  bar, rail on the left, free-space rules intact (8 DIP gaps → one-time squeeze notice).
* **Top** — mirrors it: the pill still embeds in the bar, the flyout hangs **below the
  taskbar bottom + 12 DIP**, rail still left; everything else (400×192 flyout, free-space
  rules, 12 DIP edge margin) is the bottom behavior transposed.
* **Left / right** — no horizontal room, so the island **pauses**: the pill and flyout
  hide, drawing and animation stop, but clipboard capture and all timers keep running.
  One **notice card** per edge change (360×176, `design::NOTICE_W/H`) explains it with
  two exits — **Open taskbar settings** (`ms-settings:taskbar`) and **Quit island**; Esc or
  an outside click dismisses the card but **keeps the island paused**. The tray menu
  shows a grayed `Paused` row while paused, a finished countdown posts a `Timer
  finished` tray notification instead of an ended banner (there is no pill to show it
  on), and moving the bar back to the top/bottom **auto-resumes**. The primary monitor
  only. `NOTICE_BODY` copy in `render.rs` is a draft pending the owner's confirmation.

### `--simulate-edge`

`taskbar-island.exe --simulate-edge top|bottom|left|right` (`anchor::set_simulated_edge`)
transposes the bar onto any edge of the same monitor, so all four paths can be exercised
on a machine whose real taskbar never moves — including the pause/resume cycle. Parsed
in `main` before any geometry runs.

**Harness limit:** the flag never moves the *real* bar, and `anchor::pill_child` computes
the child's `top` against that real bar. On a synthetic top edge a `WS_CHILD` pill
therefore lands at `top = 0 - taskbar_top`, clipped outside its parent — invisible, no
hit-test — while a real top bar moves the parent with it, which a harness cannot do.
`anchor.rs` is byte-identical across v0.12.0 → v0.13.1, so this is a harness limit, not
a regression; since v0.13.1 has no mode left to switch to, `tools\tests\edge-smoke.ps1`
skips the synthetic top-edge open/close cycles with an honest note and runs them on the
real bottom edge instead.
