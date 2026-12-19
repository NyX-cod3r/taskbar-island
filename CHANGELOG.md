# Changelog

All notable changes to TaskbarIsland are recorded here. The format follows
Keep a Changelog; versions follow the owner's x.y.z scheme (the app stays on
0.x until the owner approves 1.0.0).

## 0.13.5 (2026-12-20)

### Fixed

- **The call card's Open button is a section of its box now, not a chip
  floating inside it** (owner). The block sits flush against the box's right
  edge and is as tall as the box, with every corner on the box's radius — the
  outer ones follow the box's edge, the inner ones sit against the `Phone Link`
  wording — and the 10 DIP gap around the old chip is gone; pressing it
  darkens the fill instead of shrinking it away from the box's edge. The tint
  is translucent (green 16 %), so the shape is one rounded fill: a squaring
  pass on top would composite the tint twice and leave a lighter strip down
  the seam.

## 0.13.4 (2026-12-19)

### Added

- **An arrow now sits between the two marks in the Open button.** The chip
  reads handset → Phone Link mark (`IconId::Arrow`, a shaft plus chevron head
  at the same 2.0 stroke and round caps as the handset). The row is three
  glyphs wide, so the button grew from 64 to 88 DIP
  (`CALL_OPEN_W = pad×2 + icon×3 + gap×2`); the idle box's button follows, and
  the chip still fits the box row with room to spare.

## 0.13.3 (2026-12-16)

### Fixed

- **The Open button shows the real Phone Link mark instead of an arrow-like
  glyph.** `IconId::PhoneLink` used to be a phone outline with a scaled Feather
  `link` inside it, which read as `->` at 17.6 DIP. It is now the app's own
  icon from the installed package
  (`Microsoft.YourPhone_…\Assets\AppTiles\AppIcon.svg`): the landscape screen
  with the portrait phone in front of it, breaking through the screen's bottom
  edge. The screen's outline is broken where the phone crosses it, so the phone
  reads as the front object; the mark stays a single-colour stroke because the
  button draws one flat ink.
- **The call card can no longer show a window title as the caller.** The card
  read *Non Client Input Sink Window* during a real call: that name is the
  `Pane` node Windows puts at the top of every Phone Link window
  (`class=InputNonClientPointerSource`), and the caller picker only skipped
  `Window` nodes, so the first pane won. Sources A/B/D (`caller_of`) and source
  C (`caller_in_window`) now accept only `Text` / `Edit` / `ListItem` nodes and
  additionally reject any name that ends in `Window`, so chrome can never reach
  the card title or the pill.

## 0.13.2 (2026-12-15)

### Changed

- **One installer — the engines are downloaded at install time (owner).** The
  two-installers split is gone: `TaskbarIsland-Converters-Setup.exe` (128.7 MB)
  was never published on any release, so the welcome text pointing users at it
  was a dead end. `TaskbarIsland-Setup.exe` stays **3.9 MB** and now carries the
  engine choice itself — the same per-engine checkboxes the pack offered
  (FFmpeg, Pandoc, Tesseract). Setup downloads **only the engines you keep
  ticked** from the pinned
  [`engines-v1`](https://github.com/NyX-cod3r/taskbar-island/releases/tag/engines-v1)
  release (101 MB / 40 MB / 57 MB), verifies each zip against a SHA-256
  compiled into `installer\engines.iss` and unpacks it with Windows' own
  `tar.exe`. Nothing third-party is packed into the setup, so the artifact
  that gets code-signed still contains only our own files (`docs/signing.md`).
  Honest arithmetic: Pandoc alone costs 40 MB instead of 128.7 MB, while
  ticking all three costs ~199 MB of download — the old pack instead shipped
  644 MB of payload inside its installer, and nobody could choose less.
- **Tesseract now ships with English OCR data.** `tessdata\eng.traineddata`
  (3.9 MB, `tessdata_fast` 4.1.0, Apache-2.0) is inside `tesseract.zip`, so an
  install that ticks Tesseract gets working OCR instead of the "0 OCR
  language(s)" state every previous payload had. `osd.traineddata` is still
  absent (orientation detection only).
- **The tray's "Manage engines…" runs the single setup.** It prefers the
  `TaskbarIsland-Setup.exe` copy the installer keeps beside the app and only
  falls back to an old pack copy left behind by a 0.9–0.13.1 install, so the
  modify flow restores exactly the engine selection recorded last time.
- **Upgrades clean up the old pack.** Setup removes the pack's Apps & Features
  entry (`{6E1F0C7B-…}`), the uninstaller that entry pointed at and the stale
  `TaskbarIsland-Converters-Setup.exe` copy beside the app — all three pointed
  at a product that no longer exists. The engines themselves stay.
- **Silent installs can stay offline** with `/NOENGINES` (mirrors `/NOUPDATE`).
  Without it a silent run that cannot fetch a ticked engine **fails loudly**
  rather than shipping a half-configured app; an interactive run asks whether
  to continue without that engine.

### Removed

- `installer\converters.iss`, `tools\engine-includes.ps1` and
  `tools\build.ps1 -Mode Converters` — the pack has no separate build any
  more. `installer\engines.iss` is now a fragment of the single setup: it
  holds the components, the download/verify/extract flow and the selection
  persistence, and no longer takes an engine payload folder at build time.

## 0.13.1 (2026-12-14)

### Changed

- **The island always embeds into the taskbar (owner).** The v0.13.1 report: with
  TranslucentTB running the pill did not embed — that is the §4 coexistence fallback
  working exactly as designed, and the owner's answer was *"keep it always no need of
  options at all"*. `create_pill_window`, `guard_pill` and `rebuild_pill` now embed
  unconditionally, so a running TranslucentTB no longer moves the pill out of the bar.
  The one-shot `EMBED_REFUSED` latch stays as a pure failure path: a genuine
  `SetParent`/`SetWindowPos` refusal keeps the pill separate until the next
  `TaskbarCreated` rather than retrying `SetParent` every 2 s against a bar that will not
  have us, and it is now the only thing that can still produce the separate pill.
  `src/anchor.rs` is byte-identical to v0.12.0 — no taskbar geometry changed. Evidence
  and the crash watch-list: `docs/compat.md`.
- **The no-call card's two rows are pinned to the ends of the content column (owner).**
  The `No active call` header sits flush with the top of the 176 DIP content column and
  its box flush with the bottom, so the leftover opens as **one gap in the middle**
  (80 DIP at the reference size) instead of empty bands above and below both rows — the
  owner's *"leave the space in middle instead, so align the item again"*. The layout is
  the pure `design::call_idle_row_tops`, covered by
  `call_idle_rows_pin_to_the_column_ends`; only the `None` state moves, live / incoming /
  dialing / ended keep their three-row layout.
- **The Open Phone Link button is icon-only (owner).** The huge `Open <app>` text label
  is gone: the green chip now carries two glyphs, the handset and the new Phone Link
  mark (`IconId::PhoneLink` — the phone outline with the chain link inside its screen),
  and shrank from 105.6/111.2 DIP to 64 DIP wide (`design::CALL_OPEN_W`). Same tinted
  fill, hover lift, press darken, `Element::CallOpen` hit rect and the
  `Open Phone Link` tooltip — only the face changed; both the idle card's box and the
  `None`/`Ended` box use it.

### Removed

- **`Taskbar mode` and safe mode (design section 4),** gone with the always-embed
  decision: the tray submenu (Auto / Always embedded / Always separate), the `TaskbarMode`
  enum and its `taskbarMode` key in `settings.json`, `WM_APP_PILL_MODE` (`WM_APP + 57`),
  `taskbar_mode()` / `embed_allowed()` / `apply_taskbar_mode()` / `note_safe_mode()`, the
  safe-mode balloon, and **`src/coexist.rs` in full** — the ToolHelp launch scan, the
  Explorer module snapshot, the WMI `__InstanceCreationEvent` watcher and the
  `WM_APP_TOOL_DETECTED` arm. `main` no longer calls `CoInitializeSecurity` (it existed
  for that watcher; `CoInitializeEx(STA)` stays, `anchor::scan_initial` needs UIA), and
  the `Win32_System_Diagnostics_ToolHelp` / `Win32_System_Wmi` windows-rs features are
  dropped with it. A `settings.json` written by ≤0.13.0 still loads: the loader ignores
  unknown keys, so a stale `taskbarMode` is simply never read.

## 0.13.0 (2026-12-03)

### Changed

- **The Convert card is rebuilt around a recipe model (shelf research
  §3.1-§3.2).** The option-tab strip is gone: every tile now comes from a
  compiled-in recipe — a **Quick row** of at most nine tiles plus `More`
  (`registry.quick`), and a paginated **More list** framed by `Back`/`More`
  (`registry.more`, stride 8, `ConvertSession.more_page`), so all 81 remaining
  recipes are reachable with no scrolling and no tabs. The shell keeps the
  shared card grid and the fixed sizes in `design.rs`; tiles are data — an
  `icon` glyph or, when the title fits, the title itself, with the `label`
  column as tooltip and accessibility name.
- **The card fill is fully opaque in both taskbar tones** (`design::FLY_FILL_A`
  = 1.0, was 0.95): nothing on the desktop is readable through an open card.
  DWM's `DWMWA_SYSTEMBACKDROP_TYPE` acrylic was measured and rejected rather
  than used — `tools/spike-acrylic/RESULTS.md`.
- **Convert jobs are argv-only and supervised (§3.5).** One heavy job or up to
  three light ones run under `CREATE_NO_WINDOW` + `BELOW_NORMAL_PRIORITY_CLASS`
  + a Job Object that kills the whole tree on exit; progress arrives on
  `-progress pipe:1 -nostats` and the UI draws at most 4 updates/s; cancel
  kills the process tree and removes the temp file; output lands as
  `name.tmp-<random>.ext` → `name (1).ext` and never overwrites; a 120 s
  watchdog fails a stalled job; the last 20 finished rows stay on screen.
- **Passwords never touch argv or the log (§3.8).** The PDF password option is
  passed through an environment variable or a temp file only; the Show-command
  copies the argv with passwords masked.

### Added

- **114 recipes across 8 category files** (`assets/recipes/*.json`, 93,606
  bytes against the 300 KB budget): audio 4, document 20, image 22, ocr 7,
  pdf 16, presentation 5, spreadsheet 8, video 22 — 33 quick / 81 more, 69
  non-default option overrides covered by tests. The JSON is parsed by the
  dependency-free `src/json.rs` and registered through `recipe::SOURCES`; the
  schema is validated twice, in `build.rs` before windres (a malformed recipe
  fails the build) and by `recipe_schema::validate` at runtime.
- **Engine requirements gate visibility, not availability (§3.1).** A recipe
  shows only when *every* step's engine has a candidate passing
  `requirements_met` (probed once at startup and again only when an engine's
  size/mtime changes — no polling; warm probe 8.4 ms); a recipe whose engine
  is missing is hidden entirely, never shown-and-dead. `pdf.searchable` is the
  one spec recipe that cannot be one (its per-page loop lives in `poppler.rs`)
  and is documented as dropped.
- **Content detection (§3.2).** Magic bytes → ffprobe → extension, in that
  order; a same-kind batch becomes one batch of options, a mixed drop becomes
  side-by-side groups; folder drops expand recursively, sorted, capped at 500
  files with reparse points skipped.
- **Nine option types** (`choice`, `segmented`, `slider`, `stepper`, `toggle`,
  `size_target`, `time_range`, `text`, `language_multi`, `password`) with
  `show_if` / `enable_if` in the data (a failed condition hides the row, it
  never dims it) and presets that apply over current values.
- **Native steps and folder delivery.** `Step.native` names a built-in op
  dispatched by `convert::native::run()` (`csv→json` for `sheet.to.json`),
  `Step.tool` swaps in a sibling binary, and `Step.folder` lets `pdf.split`,
  `pdf.extract.images` and `present.to.png` deliver folders; `min_inputs`
  (e.g. `zip.create` needs 2) is schema-validated.
- **Live Convert end-to-end tests.** `tools\tests\convert-e2e.ps1` drives the
  installed release shelf → Convert → quick grid → More → Back → `image.to.png`
  and fails unless `photo.png` appears, on both dark and light themes
  (`-Light`), with `Repair-Card` proving which view is open from tile pixels.

### Fixed

- **A recipe spanning engines showed and then died.** `Recipe::visible`
  required only the first step's engine, so the OCR→Pandoc chain appeared with
  Pandoc missing and failed on run; visibility now requires a passing candidate
  for every step (`recipe::tests::recipes_hide_when_the_engine_is_missing`
  covers the chain cases).
- **More-page overflow.** More than ten `more` recipes pushed tiles past the
  option strip; the More list now paginates (`every_more_recipe_is_reachable_
  across_the_pages` walks all 81).

## 0.12.0 (2026-11-28)

### Changed

- **The island follows the taskbar to a top edge (design section 2).** A top
  bar mirrors today's behaviour: the pill keeps the same slot in the free
  left band and the card opens *downward*, hanging `FLY_TOP_GAP` (12 px, the
  brief's) below the taskbar's bottom edge instead of `GAP_TASKBAR` above its
  top. The island window's height is `t + FLY_TOP_GAP + FLY_H +
  WINDOW_TOP_PAD` on **both** horizontal edges, so an edge flip is a
  position-only move — the composition swapchain cannot resize at runtime and
  must not need to. The flyout stays **400 x 192** (the owner rejected the
  brief's 500 x 240) and `Island position` stays Auto-only.
- **The paused notice card now carries the brief's copy (design section 3).**
  Title `Island needs a top or bottom taskbar` (one line at 15 px semibold,
  ~263 DIP of the 328 DIP inner width), body `Your taskbar is on the left. /
  Move it to the top or bottom, or close the island.` and the primary button
  `Open taskbar settings`. The body names the **real** edge — the design PDF
  says "on the left" because that is the edge its screenshot shows, and the
  island pauses on either side edge, so shipping that sentence verbatim would
  be wrong on a right-hand bar. The renderer never word-wraps
  (`WORD_WRAPPING_NO_WRAP` breaks only at a carriage return), so both body
  lines are explicit and fit the inner width.
- **Idle call card (design section 7).** The "No active call" state loses the
  dimmed `Hold` / `End call` / `Mute` row and the `Phone Link calls show up
  here` line. The `None` layout is a header row (60 DIP tile at green `#4ADE80`
  18 %, 28 DIP phone glyph, `No active call` at 18 semibold) over a bottom box
  (radius 6, white 6 %, `Phone Link` at 14 semibold beside a 132 x 44 green
  16 % `Open` button). Live, incoming and dialing states are untouched, as are
  the pill, the progress line and every other label and tooltip.

### Added

- **Top and bottom taskbar edges (design section 2).** The edge comes from
  `SHAppBarMessage(ABM_GETTASKBARPOS)`'s `uEdge` with a rect fallback, and is
  re-read on `LOCATIONCHANGE`, `WM_SETTINGCHANGE`, `TaskbarCreated` and a
  display-DPI change behind a 150 ms debounce (`design::EDGE_DEBOUNCE_MS`).
  Bottom keeps v0.11's behaviour exactly; top mirrors it.
- **Left/right taskbars pause the island (design section 3).** A side edge
  hides the pill and the card while clipboard capture and every timer keep
  running, and raises **one** notice card per edge change (360 x 176,
  `design::NOTICE_W` / `NOTICE_H`) with `Open taskbar settings`
  (`ms-settings:taskbar`) and `Quit island`; Esc or an outside click drops the
  card but keeps the island paused until the bar moves back to a horizontal
  edge, which auto-resumes with no notice. The tray menu gains a paused row,
  a `Timer finished` tray notification is raised while paused, and the whole
  state lives on the primary monitor only.
- **Coexistence with other taskbar tools (design section 4).** TranslucentTB,
  Windhawk, ExplorerPatcher, StartAllBack, TaskbarX and RoundedTB are detected
  at startup and through a process watcher; a hit puts `Auto` into **safe
  mode**, where the card window draws the pill itself instead of handing the
  bar a `WS_CHILD` another customizer may reject. A new **Taskbar mode**
  tray setting — `Auto` / `Always embedded` / `Always separate` — is
  remembered in `settings.json` (`taskbarMode`), `Always embedded` is the
  owner's explicit override of the safety net, and a failed embed falls back
  to the separate pill. `TaskbarCreated` re-attaches within a second.
  Measured: TranslucentTB clear / blur / acrylic x both pill modes, all six
  combinations open and close the card cleanly with no event 1000/1002 and no
  new crash dumps. See `docs/compat.md`.
- **`--simulate-edge top|bottom|left|right`.** Geometry is only in
  `anchor.rs`, so a machine whose real bar never moves can still exercise all
  four edges: a second launch posts the edge to the running island
  (`anchor::WM_APP_EDGE_SIMULATE`) and exits, and the island applies it
  through the same 150 ms debounce the real bar uses.
- **Acceptance script `tools\tests\edge-smoke.ps1`.** Drives the §5/§6
  checklist end to end on the installed copy: 20 open/close cycles per edge,
  all four flips through the debounce, pause/notice/dismiss/resume, 20 clicks
  on each of Start, the clock and quick settings with a pill-blink sampler,
  Explorer restart re-attach, a fullscreen window, the material x mode
  matrix, and Event Viewer / CrashDumps counters. It also detects the wedged
  taskbar (`EnumWindows` missing `Shell_TrayWnd` while `FindWindowW` still
  finds it) and restarts Explorer before the embed phase, because that is the
  only thing proven to clear it.
- **Docs**: `docs/compat.md` (§4, what each tool does to the bar and what we
  do about it) and the Modes section of `docs/taskbar-modes.md`.

### Fixed

- **The taskbar edge was read from `SHAppBarMessage`'s return value.**
  `ABM_GETTASKBARPOS` returns a success code, and `1` is `ABE_TOP`, so every
  bar was reported as a top edge. The edge is `data.uEdge`
  (`anchor::appbar_edge`), with the returned rect as the fallback when it is
  out of range. Found by `edge-smoke.ps1`'s first check, which now asserts
  `anchor.edge: raw=… uEdge=… rc=… -> Bottom`.
- **A refused embed now says which half failed.** `pill.embed: refused` is
  followed by `(parent=… setpos=… taskbar=… tray_visible=…)`, so "the pill
  is not a child" and "the taskbar window could not be found" are no longer
  the same log line.

## 0.11.0 (2026-11-22)

### Changed

- **One shared card grid (design section 1).** Every card (Music, Timer,
  Call, Shelf, Clipboard and the output sheet) lays out inside one content
  rectangle: the flyout interior minus the 48 px rail minus `CARD_PAD = 8`
  DIP on all four sides (434 x 222 at the reference size), with no
  card-private outer margin - only gaps between a card's own elements. The
  rail is 48 px: five 36 x 36 r6 buttons, 6 px gaps, 8 px top padding, a
  1 px white 8 % divider and a 3 x 18 accent bar. `--debug-layout` draws the
  shared rect as a single cyan box plus each card's used bounds, and a unit
  test fails if any card's root rect drifts from the shared one. Idle and
  empty states keep the identical layout, dimmed.
- **Music card (design section 2).** Replaced: an album-colour radial glow
  top left (30 %, about 280 x 190) plus a faint one bottom right (10 %;
  `#FF6B8A` when there is no album colour, none while empty); a 96 x 96 r8
  art tile with an album-colour shadow; title at 22 px semibold over line 2
  (artist at 80 % white, a 12 px gap, then the source app at 52 %, resolved
  from the session's source AUMID); a 36 x 36 output button at the far right
  with a device-name tooltip; the wavy progress bar (wavelength 20,
  amplitude 3, stroke 3 round cap, 700 ms per wave, flattening in 320 ms on
  pause, 4 x 18 thumb) over the elapsed / `-m:ss` remaining row; and centred
  controls (shuffle 44, previous 56, white 76 x 56 play, next 56, repeat 44).
  "Nothing playing" keeps the whole layout dimmed with `--:--` and disabled
  controls - only the output button stays active.
- **Timer card (design section 3).** Set view: a 48 px header (amber tile,
  name, sub-line, "No timer"), the 64 px stepper (`-` / 40 px tabular
  `MM:SS` with its caption / `+`, 1..180, hold-to-repeat after 420 ms then
  every 110 ms), a presets row (`5 min` / `15 min` / `30 min` - the button
  matching the current time fills amber 20 % and the two controls stay in
  sync), and a full-width amber Start. Running view shares the same shell:
  ring header with the label and total, 56 px time-left over an amber wavy
  bar, and four equal controls (Pause/Resume amber, `-1 min`, `+1 min`,
  Stop).
- **Call card (design section 4).** The same three rows in every state
  (header 60 / box 60 / buttons 66): the header carries a 60 x 60 caller
  tile, name, sub-line and right-aligned status; the white 6 % box holds the
  state with its action inside (`Open Phone Link` when idle, a pulsing green
  dot when incoming, the device name + sub-line + green `Output` button when
  active); the button row is three exactly equal `Hold` / `End call` /
  `Mute` (or equal `Decline` / `Answer` when incoming), dimmed to 38 % but
  in place when idle. Hold and Mute only show `On hold` / `Muted` after
  Phone Link's own UIA button confirms - never a faked state.
- **Output sheet (design section 6).** Restyled onto the shared grid: it
  still slides up inside the fixed flyout (240 ms,
  `cubic-bezier(.2,.9,.25,1)`, rgb(38,38,38), 8 DIP padding) with a 36 px
  header (`Play on` / `Call audio` + a 36 x 36 close) and 44 px music /
  52 px call rows - 32 x 32 icon tile, name, sub-line, check on the current
  device. Behavior is unchanged from 0.9.0 (policy-config endpoint set,
  `IMMNotificationClient` refresh, Cast panel, Phone transfer).
- **Shelf and Clipboard (design section 5)** were kept as built and
  re-checked against `CARD_PAD`: the 36 px toolbars, the 4 x 2 equal-tile
  grid, and the clipboard header's five filter icons over `n / 30` with
  36 px text / 56 px image rows.

### Added

- **The pill lives in the taskbar (design section 8).** `TaskbarAl` in
  `HKCU\...\Explorer\Advanced` is watched with `RegNotifyChangeKeyValue`
  (no polling): icons centered (`1`) parks the pill in the empty left side
  exactly 12 DIP from the screen edge (the old Widgets slot), icons
  left-aligned (`0`) parks it in the free band before the system tray with
  an 8 DIP gap, flush right when the band is too narrow plus a one-time
  "Not enough room on the taskbar for the island" tray notice. The free
  bands come from UI Automation walks of the taskbar (`TaskbarFrame` icon
  group, `TrayNotifyWnd`), re-scanned on alignment changes, UIA structure
  events (debounced 150 ms), DPI change and `TaskbarCreated`; every move is
  a 200 ms ease-out slide and every placement clamp lives in `anchor.rs`.
  Auto is the only mode - the spec's `Island position` tray menu was
  dropped per the owner's instruction. An alignment flip gets its own
  one-shot 900 ms debounce because Windows slides the icon group for about
  550 ms (measured): the old single 150 ms debounce scanned the half-way
  group, Auto mis-picked the tray band, and no later event corrected it.

### Fixed

- **The island no longer hides behind the taskbar (design section 7,
  Stage A).** The pill is a `WS_CHILD` of `Shell_TrayWnd`, painted with the
  same DirectComposition swap chain and hit-tested through its own rounded
  window region. Opening Start, clicking taskbar elements and auto-hide can
  never hide or blink it because it *is* part of the taskbar; the old
  fullscreen-hiding logic for the pill is gone (the flyout still hides for
  fullscreen). The `tools\spike-embed\` spike answered feasibility first:
  `HWND_TOP` above the taskbar's XAML bridge heals once and holds (the
  spike's original `insert-after-bridge` heal fired 334x and never stuck),
  re-embed on `TaskbarCreated` is immediate, and the visibility-change
  counter records zero unexpected changes. On `explorer.exe` restart the
  pill re-finds the new `Shell_TrayWnd` and re-embeds without restarting
  the app (verified live: new taskbar handle, placement still correct).
- **The island appears the moment the auto-hidden taskbar reveals (owner
  bug 1).** The pill child's rect is parent-relative, so a sync that ran
  while the bar was tucked baked the hidden offset (`top = card - bar`);
  on reveal the child rode the parent up 58 px, landed above the parent's
  client top and stayed clipped until the next 2 s guard tick - "sometimes
  delayed, sometimes instant" depending on timer phase. A
  `SetWinEventHook` on `EVENT_OBJECT_LOCATIONCHANGE | SHOW | HIDE`,
  filtered to `Shell_TrayWnd`, now posts `WM_APP_TASKBAR_MOVED` on every
  taskbar move/reveal, and the handler re-anchors and re-aligns the child;
  `sync_pill_child` also runs at the end of every `sync_anchor` visible
  path, and startup no longer bails out when the bar is hidden at launch
  (fullscreen/presentation still gates). Verified live: the hook fired on
  an Explorer restart, origin alignment (`pill.Top == card.Top`) held
  across 124 reveal samples and both restarts, and the island survived.
  *Auto-hide itself cannot be forced in the test environment (three
  approaches failed), so a natural hide -> reveal cycle still needs a check
  on the owner's machine.*
- **The island no longer stutters when windows open or unrelated settings
  change (owner bug 2, "measure everything").** Two measured hot spots:
  every system window open used to pay a cross-process UIA subtree dump
  (<= 400 nodes) just to decide it was not a toast - `toast.read timed
  out after 500 ms` appeared regularly in the old log - and every write
  under `Explorer\Advanced` used to trigger a 900 ms alignment wait plus a
  full taskbar rescan. The dump is now gated behind
  `looks_like_toast(class, width, height)` and the registry watcher only
  reacts to a real `TaskbarAl` flip (structure events still reach the
  scanner via UIA within 150 ms). Verified live: 5 windows opened/closed
  cost 625 ms / 9 s with zero UIA timeouts, a sibling registry write
  produced zero log lines and zero slides, each `TaskbarAl` flip still
  produced exactly one debounced slide in both directions with no squeeze
  notice, idle CPU is 16-47 ms / 10 s, card-open 0 ms / 10 s and
  music-playing 656 ms / 10 s (the 80 ms wave tick, unchanged).

## 0.10.0 (2026-11-16)

### Changed

- **Slim activity rail (design section 1).** The side rail narrows to 48
  design px (38.4 DIP): five 28.8 x 28.8 r6 buttons with 14.4 px glyphs,
  6.4 DIP gaps, a 2.4 x 14.4 accent bar and a 1 px white 8 % divider. The
  content column widens to 346.6 DIP - shelf tiles become 78.65, convert
  options 62.92 and the music chip 122.6 so it still fills exactly what the
  transport row leaves. Tokens and `design-tokens.json` follow the rail.
- **Call card (design section 2).** Three equal rows (header / connected box
  / action row) fill the fixed 178 DIP content column with 48.67 DIP rows and
  16 DIP gaps: the header keeps the caller over its sub line and the
  right-aligned state word, the connected box shows the device name over its
  meta line with signal bars (14.4 x 12.8) and an in-box green Output chip
  (105.6 x 35.2), and the action row is three equal Hold / End call / Mute
  buttons. Incoming calls get an equal Decline / Answer pair, and the idle
  card offers "Open Phone Link". The Output chip opens the same output sheet
  0.9.0 shipped ("Call audio", 44 px rows), sliding up inside the fixed
  flyout - it never resizes.
- **Honest Hold.** Hold/Resume drives Phone Link's own UIA button: the
  control stays disabled with "Hold isn't available for this call" until a
  400 ms probe has seen Phone Link's own Hold button *for this call*, "On
  hold" appears only once Phone Link confirms a Resume button exists, and the
  state is dropped the moment the call ends. A held state is amber.

### Added

- New glyphs for the call card: PhoneEnd (hang-up handset), Headphones,
  ChevronUp and PhoneDevice, baked into `src/icons.rs` from the design SVG
  paths.

## 0.9.0 (2026-11-15)

### Added

- **Output picker (spec 4).** A chip with the device icon, the real default
  device name (ellipsized) and a chevron sits at the end of the music
  controls row (105 x 36) and between mute and End on the call card
  (150 x 44). It opens an output sheet that slides up *inside* the same
  flyout (240 ms, `EASE_CONTENT`, full flyout size, `rgb(38,38,38)`, 12/16
  padding, 44 px rows with a 28 x 28 tile, name, sub line and a check on the
  current device) - the flyout never resizes. The music list is every active
  render endpoint plus "Cast to a device..." (sub: "Phone, tablet or TV"); the
  call list is the Bluetooth hands-free endpoint, the PC speakers and
  microphone, and Phone. Choosing a device sets the default for all three
  roles through `IPolicyConfig::SetDefaultEndpoint` (failures fall back to
  `ms-settings:sound`), the call row also sets the communications default,
  and Phone hands the call over through a UIA invoke
  (`Phone` / `Transfer to phone` / `Transfer call`) with an honest
  "Open Phone Link to transfer" fallback. An `IMMNotificationClient` watcher
  refreshes the list when devices appear or the default changes - no polling.
- **Music two-line text (spec 5).** Line 1 is the title (16 px, semibold,
  ellipsis); line 2 is the artist at 78 % white, a 12 px gap and the source
  app at 52 %, resolved from the session's `SourceAppUserModelId` (browsers
  report their page, e.g. YouTube Music, Spotify, Chrome). Art stays 72 x 72
  at radius 8; the freed space holds the wavy progress bar, the controls row
  and the output chip.
- **Timer stepper (spec 6).** The 5/10/15 presets are gone. The set view is
  `-` (56 x 56) / big MM:SS time / `+`, range 1..180 minutes, default 15,
  hold-to-repeat (first repeat 420 ms, then every 110 ms, released on mouse
  up, leave or capture loss) and a full-width amber Start button. The running
  view is ring tile (56 x 56), name and status, time left at the right, the
  wavy bar with elapsed and total, then pause (48 x 40), -1 min, +1 min and
  stop (40 x 40). One shell height serves both views, so the flyout never
  resizes when the countdown starts; the pill shows the time left and pulses
  amber when it ends.
- **Flyout motion (spec 7).** The card morphs out of the pill rect over
  460 ms on `cubic-bezier(.2,1.1,.3,1)` and leaves over 260 ms on
  `cubic-bezier(.4,0,.2,1)`; content holds for 160 ms and then fades in over
  280 ms. The card is laid out at its final size throughout - only the
  surface's scale and translate move - so nothing inside re-flows mid-open,
  and the window region plus hit test follow the painted rect, so the
  un-painted area around a half-open card never swallows a click. Closing on
  outside click, Esc or 700 ms after the pointer leaves is unchanged.
- **Wave and progress per spec 7.** Wavelength 20, amplitude 3, stroke 3 with
  round caps, one wavelength every 700 ms (was 1.2 s), track 3 px at white
  22 %, thumb 4 x 18 white. The music and timer wave rows grew to 20 DIP so
  the taller thumb sits inside its own row.
- **Split installers, single-source identity, CI draft release.** The core
  setup (`TaskbarIsland-Setup.exe`: our executable plus `LICENSE`/`NOTICE`,
  nothing else) is separate from the optional **Converters pack**
  (`TaskbarIsland-Converters-Setup.exe`, third-party engines only), so the
  artifact that gets code-signed contains only our own binaries; the tray's
  "Manage engines..." now prefers the pack and still falls back to the
  pre-0.9 setup copy. `version` and `[package.metadata] product-name` in
  `Cargo.toml` feed the exe's VERSIONINFO (`build.rs` renders
  `assets/app.rc`) and Inno Setup (`/DMyAppVersion`, `/DMyAppName`), with
  `version_tests` failing the suite if a literal copy reappears. Bumped to
  0.9.0.
- **`.github/workflows/release.yml`.** On a `v<x.y.z>` tag a clean runner
  builds the core installer from source, runs the tests, **fails when the tag
  disagrees with `Cargo.toml`**, hashes the installer and uploads the setup,
  its SHA-256, the update payload and `manifest.txt` to a **draft** release -
  never publishing and never using a stored secret.
- **Release and signing docs.** `README.md` (with the *Code signing policy*:
  author / reviewer / approver roles, the no-network privacy statement,
  SmartScreen explanation and a SignPath Foundation line kept as a pending
  placeholder), `docs/signing.md` (every SignPath step marked
  `[AFTER APPROVAL]`) and `docs/release-process.md`
  (bump -> test -> merge -> tag -> CI draft -> sign -> owner publishes).
- **License audit.** The core installer ships no third-party code and every
  Rust dependency is OSI-approved; the only item whose terms are not
  verifiable from the file alone (per-language Tesseract `tessdata`) stays
  pack-only. Recorded in `THIRD_PARTY_LICENSES.md`.
- **GCC 16 / binutils manifest conflict workaround** (sourceware 34362):
  `tools\build.ps1` moves the toolchain's `default-manifest.o` aside and
  gates every release build on the exe carrying exactly one `<assembly>` root
  including our `<msix>` element (sparse-package identity, spec 3 Source B).
- **Soak harness** (`tools\soak.ps1`): samples working set, private bytes,
  handles, threads, per-interval CPU and responsiveness of the installed
  process into `target\soak\*.csv`.

### Changed

- **Call sources (spec 3).** One call-source state machine behind four honest
  sources, a `--diag-call` log (`%LOCALAPPDATA%\TaskbarIsland\diag\`) that
  masks phone numbers, and Answer/Decline/End driven through UIA or an honest
  fallback message instead of a demo state.
- **Clipboard file images (spec 2).** `CF_HDROP` payloads are classified by
  content, so a copied image file lands in *Images* with a thumbnail and the
  `FILE` badge instead of being filed as plain text.
- Tooltips flip to the left of their control when the tip would run past the
  right edge of the screen, so rail and right-hand card controls keep their
  copy on screen.

## 0.8.0 (2026-11-11)

### Added

- **Clipboard history activity (new).** A fifth activity captures text,
  links, code, colours, images and file lists through the real clipboard
  listener and keeps an encrypted, local-only history. Rows have a display
  type re-derived every frame (link, code, colour, image, files, text), mixed
  34/50 DIP heights, image thumbnails on a checkerboard, the clipboard owner
  as an optional `from <app>` line, and a 450 ms hover preview (206 x 150)
  that replaces the generic row tooltip. Captures expire after 7 days and the
  history is capped at 30 entries; the compact pill shows a transient `+N`
  badge for the batch that just landed.
- **Convert card (new).** A data-driven Convert card for eight source
  kinds (PDF, Word, spreadsheet, presentation, image, audio/video, text,
  archive) with the artboard tabs *Convert to / Optimize / Edit / Extract
  text / PDF tools / Extract / Combine*. Four new local engines join
  FFmpeg/Pandoc/Tesseract: **LibreOffice, Poppler, qpdf and Ghostscript**.
  Multi-step jobs run in a per-job workspace with equal-weight progress,
  cancellation, collision-safe delivery (`stem (2).ext`), and no deletion or
  overwrite of the user's original. Batch jobs cover image/PDF merge, ZIP
  create and extract (zip-slip, entry/size/ratio caps), batch
  convert/resize/compress/strip-metadata and native CSV to JSON. Options
  that need more input render at 40 % with a tooltip explaining what is
  missing.
- **Honest Phone Link call handling.** The Call activity derives its state
  offline from the per-user Phone Link package and its
  `DeviceMetadataStorage.json` (`"IsLinked"`): *not installed*, *not signed
  in*, *phone not connected* or *available*. When the phone cannot be used,
  the card is a single muted icon whose tooltip names the missing condition —
  no fake signal bars and no controls that have nothing to drive them. A live
  call keeps its ticking mm:ss clock, real microphone/speaker mute, and
  priority on the pill over every other activity; clicking the call pill
  opens the Call card, and the idle "Open Phone Link" button launches the
  real app.
- **Pill priority and live clocks.** The pill resolves the highest-priority
  live state independently of the open card (live call > finished timer >
  music > running timer > clipboard pop > non-empty shelf > idle). An open
  card is never yanked away by a background change; wheel/rail switches are
  one-shot user actions. Call, timer and music clocks/animations tick only
  while their state is on screen.
- **Design-system foundation.** v0.8 tokens are checked in and validated at
  test time; every card lays out in one shared `card_content_rect()`
  (400 x 192 flyout, 57 DIP rail column, 7 DIP card padding), with
  compile-time invariants for the stack heights, shelf rows and option rows.
  Version 0.8.0 lives once in `Cargo.toml` and is asserted everywhere by
  `version_consistency`; the offline source audit still passes.
- **Installer engine components.** The Inno Setup installer now offers each
  engine as a sized component (Core required; FFmpeg, Pandoc, Tesseract +
  languages, Poppler, qpdf, Ghostscript, LibreOffice) and can add or remove
  engines later from the tray's "Manage engines..." flow. Engines are
  embedded in the installer, copied only when ticked, and an engine whose
  payload is missing is never offered, packed or deleted. An explicit
  `/COMPONENTS` list from a scripted install now wins over the remembered
  selection; uninstall removes the install, shortcut, Run value and engine
  registry but keeps the user's data folders.
- **Third-party notices.** `THIRD_PARTY_NOTICES.md` ships with every install
  and lists all seven engines with version, license and source, including
  the FFmpeg GPL-3.0 build note, per-language tessdata licensing and
  **Ghostscript's AGPL-3.0**.

### Changed

- **Card padding 12 → 7 DIP** and all three cards now share the same content
  column instead of their own paddings. Shelf tiles 62 → 66 DIP, shelf
  toolbar gap 10 → 8, convert option grid 86 → 106 DIP with 8 DIP gaps,
  clipboard toolbar gap 10 → 8, clipboard list 142 DIP; each stack sums to
  exactly 178 DIP.
- **Icon-first UI**: the compact pill and card leading tiles use the four
  activity identity icons (rendered natively by Direct2D) instead of flat
  accent tiles; music still shows the real album cover when the session
  provides one.
- **Tooltips** appear after the 450 ms delay (immediate for a neighbouring
  control), flip to the left of their control when the tip would clip the
  screen edge, and cover the new rail, option, row-action and timer-button
  targets. The open card owns the wheel: only the shelf/clipboard lists
  scroll; other wheels over an open card do nothing.
- **Call idle state** is reduced to the honest muted icon described above;
  idle cards no longer draw signal bars.
- **LibreOffice is unticked on every fresh install** (it is the largest
  engine and has no setup-type entry); Ghostscript is kept with its AGPL
  notice in `THIRD_PARTY_NOTICES.md`.
- The tray menu can open the engine maintenance flow, and the installer
  upgrade path keeps the user's existing engine selection.

### Known limitations

- **PDF → DOCX and Office-family conversions are approximate.** LibreOffice
  re-lays the document; complex layouts can differ. Tooltips say
  `via LibreOffice · layout may differ` where that applies.
- **Call control depends on Phone Link.** The A2 spike returned NO-GO for
  call detection, notification/banner suppression and call actions without a
  linked phone to validate against; audio is PARTIAL. Release builds ship no
  call simulator and no fake answer/decline/end controls. Real incoming-call
  validation was not possible on this machine and is recorded as not run.
- **Engine conversions that need LibreOffice, Poppler, qpdf, Ghostscript or
  `tessdata` are skipped** on a machine where those payloads are absent
  (this release's gate run skipped 22 golden rows). The app stays fully
  offline and simply hides tiles whose engine is missing.
- The installer is unsigned, so Windows SmartScreen may warn on first run.
- The app is tested at 100 %, 125 % and 150 % scaling with the taskbar at the
  bottom (including auto-hide). A live scaling change while the app is
  running is not applied until the app restarts; Windows sends no
  `WM_DPICHANGED` to this window.
- The <15 MB RAM target is not reachable with the mandated DirectComposition
  + Direct2D stack on this GPU; the measured floor is roughly 64 MB private /
  81 MB working set with a card open, and idle CPU is still ~0.
