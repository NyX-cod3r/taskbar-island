# Coexistence with other taskbar tools

**Applies to v0.13.1** — the pill **always embeds**. `Taskbar mode`, safe mode and the
whole coexistence detector were removed in this release (owner decision, below).

Six tools customize `Shell_TrayWnd` in some way: **TranslucentTB**, **Windhawk**,
**ExplorerPatcher**, **StartAllBack**, **TaskbarX** and **RoundedTB**. Since v0.11 the
pill is a `WS_CHILD` re-parented into the taskbar, which is exactly the arrangement that
has produced the worst failure we have ever seen from this app:

* **Event Viewer 1000** — *faulting module: `explorer.exe`, unhandled exception in the
  taskbar's own window procedure* (`Shell_TrayWnd`'s wndproc), and
* **Event Viewer 1002** — *the application crashed through the Windows Error Reporting
  pipeline*, with a **WER CrashDump** on disk.

Both trace back to handing Explorer a child window while another tool has already
re-styled or subclassed the bar.

## The v0.13.1 decision: always embed

v0.12 answered that risk with a **`Taskbar mode`** choice (Auto / Always embedded /
Always separate) plus a detector that dropped the pill to a separate top-level window
under a known tool ("safe mode"). That worked as designed — and the owner reported it as
the bug: with TranslucentTB running the island did **not** embed into the bar.

> keep it always no need of options at all

So v0.13.1 removes the mechanism instead of tuning it:

| Removed | Where it was |
| --- | --- |
| `Taskbar mode` submenu + its three ids | `src/tray.rs` |
| `TaskbarMode` enum, the `taskbarMode` load/save key and its test | `src/settings.rs` |
| `WM_APP_PILL_MODE` (`WM_APP+57` = `0x8039`), `EMBED_MODE`, `taskbar_mode()`, `embed_allowed()`, `apply_taskbar_mode()`, `note_safe_mode()`, `SAFE_NOTICE` | `src/window.rs` |
| `src/coexist.rs` in full — ToolHelp launch scan, Explorer module snapshot, WMI `__InstanceCreationEvent` watcher, the `WM_APP_TOOL_DETECTED` arm, the safe-mode balloon | deleted, plus `mod coexist` and `CoInitializeSecurity` in `src/main.rs` |

What is left of §4 is one failure path:

* **`EMBED_REFUSED`** — a genuine `SetParent`/`SetWindowPos` failure latches it for the
  session, so the 2 s z-order guard does not turn into a `SetParent` loop against a bar
  that will not have us; the pill stays separate (the card window draws it, pre-0.11
  arrangement) and logs `pill.embed: refused`. It clears on `TaskbarCreated` — a fresh
  Explorer is a fresh chance. Nothing else can set or clear it.

`settings.json` files written by ≤0.13.0 stay valid: the loader ignores unknown keys, so
a stale `taskbarMode` is simply never read. `src/anchor.rs` is byte-identical to
`v0.12.0` — no taskbar geometry changed in this release.

## Why this is acceptable

* **The owner asked for it**, with the live reproduction in hand (TranslucentTB and the
  island both running when the report came in).
* **v0.13's acceptance run measured the embedded-under-TranslucentTB cells green**: all
  six material × mode combos passed with the pill a `WS_CHILD` under TTB, card
  open/close 2/2 each, `mat-*.png` shots with the pill visible, and phase 6 then found
  **0 Event Viewer 1000/1002 and 0 new crash dumps** across the whole run
  (`docs/testing.md`, "Acceptance (v0.13)").
* The historical 1000/1002 reports predate that measurement. They are the reason the
  crash-evidence section below still runs on every acceptance pass — if a tool re-breaks
  the embed, phase 6 of `tools\tests\edge-smoke.ps1` is where it shows up.

## Look test: materials × light/dark

The brief's §4 look test, reduced to what still exists. TranslucentTB's three materials
in light and dark taskbar themes — the pill must be visible, undistorted and never
double-drawn in every cell (now always the embedded pill):

| TranslucentTB material | dark | light |
| --- | --- | --- |
| Clear | ☐ | ☐ |
| Blur | ☐ | ☐ |
| Acrylic | ☐ | ☐ |

Plus, in each configuration: 20 × open/close the card with zero blinks, and 20 clicks on
each shell element (Start, clock, quick settings) with zero blinks. Driven by phase 5 of
`tools\tests\edge-smoke.ps1`.

## Crash evidence to keep watching

* **Event Viewer 1000/1002** for `explorer.exe` (`Application` log): any new occurrence
  while the island runs is a regression against this design — record the faulting module
  and whether a taskbar tool was running.
* **WER CrashDumps** (`%LOCALAPPDATA%\CrashDumps\`): a fresh `explorer.exe.*.dmp`
  alongside an island session is the same signal.
* Both were last seen in the embedded-under-a-tool configuration, which is now the only
  configuration. The look test above is the evidence.

## Known limitations

* **Five of the six tools have never been seen live.** Only TranslucentTB is installed
  on this machine, so Windhawk / ExplorerPatcher / StartAllBack / TaskbarX / RoundedTB
  have no v0.13.1 measurement behind them — and with detection gone there is no
  per-tool fallback either. If one of them misbehaves under an embedded pill, the
  symptom is the Event Viewer pair above.
* **No detector means no log marker.** `coexist.*`, `pill.mode:` and the safe-mode
  balloon no longer exist; the only embed log lines left are `pill.embed: hwnd=…` and
  `pill.embed: refused …`.
* **A refused embed stays refused for the process.** Deliberate (see `EMBED_REFUSED`);
  only an Explorer restart or an island restart retries.
