# Changelog

All notable changes to TaskbarIsland are listed here. The format follows
Keep a Changelog.

## 0.13.5 (2026-12-20)

### Improved

- The Open button on the Call card now sits flush with the edge of its
  Phone Link box instead of floating inside it: it fills the height of the
  box, its inner corners are rounded to match, and pressing it darkens in
  place instead of pulling away from the edge.

## 0.13.4 (2026-12-19)

### Added

- The Open button on the Call card now shows an arrow between the phone and
  Phone Link marks, so it reads as "open with Phone Link". The button is a
  little wider to fit all three marks, and it still fits neatly in its box row.

## 0.13.3 (2026-12-16)

### Fixed

- The Open button on the Call card now shows the official Phone Link mark
  instead of a link glyph that read like an arrow. The mark is drawn as a
  single-colour outline — the landscape screen with the phone standing in
  front of it — so it stays clear at button size.
- The Call card can no longer show a window title as the caller. During a
  call the title could read *Non Client Input Sink Window*, a name taken from
  the Phone Link window's own chrome, because the first suitable text node
  was accepted. The caller name is now read only from actual text elements and
  window titles are rejected, so the card and the pill always show the real
  caller.

## 0.13.2 (2026-12-15)

### Changed

- There is now a single installer. `TaskbarIsland-Setup.exe` stays **3.9 MB**
  and carries the engine choice itself — tick FFmpeg, Pandoc or Tesseract and
  Setup downloads only those archives from the pinned
  [`engines-v1`](https://github.com/NyX-cod3r/taskbar-island/releases/tag/engines-v1)
  release (101 MB / 40 MB / 57 MB), checks each one against a SHA-256 and
  unpacks it with Windows' own `tar.exe`. A Pandoc-only install costs a 40 MB
  download instead of the old 128.7 MB pack, and nothing third-party is packed
  into the setup, so the artifact that gets code-signed still contains only
  the app's own files. An engine already on disk is never downloaded again.
- Tesseract now ships with English OCR data, so ticking it gives working OCR
  instead of the "0 OCR language(s)" every earlier payload reported.
  Orientation detection data is still not included.
- The tray's "Manage engines…" entry now runs the single setup, so a modify
  run restores exactly the engine selection saved last time — even on a
  machine that still has an old pack copy lying around.
- Upgrading removes the old separate converters pack — its Apps & Features
  entry, its uninstaller and the stale setup copy beside the app — while the
  engines already installed stay in place.
- Silent installs can stay offline with `/NOENGINES` (alongside `/NOUPDATE`).
  Without it, a silent run that cannot fetch a ticked engine stops with a
  message instead of leaving the app half-configured; an interactive run asks
  whether to continue without that engine.

### Removed

- The separate converters pack is gone: there is no second installer and no
  pack build any more. The engine components, the download, verification and
  unpack flow and the saved engine selection all live inside the single setup.

## 0.13.1 (2026-12-14)

### Changed

- The island now always embeds itself in the taskbar. With TranslucentTB
  running the pill used to be pushed out of the bar; it now stays embedded.
  A separate pill can still appear, but only when Windows genuinely refuses
  the embed, and it re-attaches the next time the taskbar is recreated. No
  taskbar geometry changed.
- The no-call card's two rows are pinned to the ends of its content column:
  the "No active call" header sits flush with the top and its box flush with
  the bottom, so the leftover space opens as one gap in the middle instead of
  empty bands above and below both rows. Only the no-call state moves — live,
  incoming, dialing and ended calls keep their layout.
- The Open Phone Link button is icon-only. The long text label that spelled
  out the app's name is replaced by two glyphs — the handset and the Phone
  Link mark — in a much
  smaller green chip. The colour, hover and press feedback, click area and the
  "Open Phone Link" tooltip are unchanged, and both the no-call box and the
  ended-call box use it.

### Removed

- The "Taskbar mode" menu and safe mode are gone: the pill embeds into the
  taskbar on every machine, and the coexistence detection that used to pull it
  out under apps like TranslucentTB was removed with it. A settings file from
  an earlier version still loads — the stale taskbar-mode key is simply
  ignored.

## 0.13.0 (2026-12-03)

### Added

- The Convert card now offers 114 recipes in eight categories — audio,
  document, image, OCR, PDF, presentation, spreadsheet and video — shown as a
  Quick row of up to nine tiles plus a paginated More list, so every recipe is
  reachable with no tabs and no scrolling.
- A recipe appears only when every engine it needs is installed; one whose
  engine is missing is hidden instead of failing when run. Input is detected
  automatically — file signature first, then media probe, then extension —
  same-kind batches get one set of options, mixed drops are grouped side by
  side, and folder drops expand recursively (capped at 500 files).
- Nine kinds of recipe options — choice, segmented, slider, stepper, toggle,
  size target, time range, text, language and password — with rows that appear
  only when their condition holds and presets that apply over the current
  values.
- New conversion kinds: a few conversions run as built-in operations without
  an external tool, some are carried out by a companion tool, and PDF split,
  PDF image extraction and presentation-to-images deliver their results as a
  folder.

### Fixed

- A recipe that spans engines no longer shows up and then fails: visibility
  now requires every step's engine, so a chain like OCR followed by Pandoc is
  hidden while Pandoc is missing instead of dying on run.
- The More list now paginates, so a long list of recipes no longer pushes
  tiles past the options and every recipe in the list stays reachable.

### Changed

- The Convert card is rebuilt around recipes: the option-tab strip is gone,
  the tiles come straight from recipe data — an icon or the title itself,
  with the full name as tooltip and accessibility name.
- Open cards are fully opaque in both taskbar tones, so nothing on the
  desktop is readable through them.
- Convert jobs run quietly and supervised: one heavy job or up to three light
  ones at a time, with no visible console, live progress, a cancel that stops
  the whole job and removes its temp file, output never overwritten (it lands
  as `name (1).ext`), a stall watchdog, and the last 20 finished rows kept on
  screen.
- Passwords are never passed on a command line or written to a log; the
  Show-command copy masks them.

## 0.12.0 (2026-11-28)

### Added

- Top and bottom taskbars are fully supported. The bar's edge is detected and
  re-read whenever the taskbar moves, the display changes or the taskbar
  restarts; on a top bar the card opens downward, just below the bar, and a
  bottom bar behaves exactly as before.
- Left/right taskbars pause the island: the pill and the card hide while
  clipboard capture and every timer keep running, and one notice card explains
  what to do — "Island needs a top or bottom taskbar", with an "Open taskbar
  settings" button and a "Quit island" option. Dismissing the notice keeps the
  island paused; it resumes
  automatically when the bar returns to a horizontal edge, the tray menu shows
  a paused row while paused, and a tray notification is raised. This applies
  to the primary monitor only.
- Coexistence with other taskbar tools: TranslucentTB, Windhawk,
  ExplorerPatcher, StartAllBack, TaskbarX and RoundedTB are detected at
  startup and while running. Under them the island falls back to drawing the
  pill itself instead of embedding it in the bar, and a new "Taskbar mode"
  tray setting — Auto / Always embedded / Always separate — is remembered for
  anyone who wants to override that. A failed embed also falls back to the
  separate pill, and the island re-attaches within a second of the taskbar
  being recreated.
- `--simulate-edge top|bottom|left|right` lets a machine whose bar never
  moves exercise all four edges: a second launch posts the chosen edge to the
  running island, which applies it through the same debounce as a real bar.

### Fixed

- A taskbar on the top edge was mis-detected for every bar: the app-bar
  call's success code was mistaken for the edge value, so every position
  reported as top. The edge is now read from the call's own structure, with
  the returned rectangle as a fallback.

### Changed

- The pause notice now carries its full copy: the title "Island needs a top
  or bottom taskbar", a body that names the real edge ("Your taskbar is on
  the left. Move it to the top or bottom, or close the island.") and a primary
  "Open taskbar settings" button that opens Windows taskbar settings.
- The no-call card is simplified. The dimmed Hold / End call / Mute row and
  the "Phone Link calls show up here" line are gone; the state now shows a
  "No active call" header over a box with the Phone Link label and an Open
  button. Live, incoming and dialing calls, the pill, the progress line and
  every other label and tooltip are untouched.

## 0.11.0 (2026-11-22)

### Added

- The pill now lives in the taskbar itself. With centered icons it parks in
  the empty band at the left edge of the screen; with left-aligned icons it
  sits in the free band before the system tray, flush right when that band is
  too narrow, with a one-time "Not enough room on the taskbar for the island"
  tray notice. It slides smoothly when the alignment changes and follows
  taskbar restarts, display changes and icon moves without polling. Automatic
  placement is the only mode.

### Fixed

- The island no longer hides behind the taskbar: the pill is part of the
  taskbar now, so opening Start, clicking taskbar elements or auto-hide can
  never hide or blink it. It re-attaches by itself after the taskbar
  restarts, with no app restart. The card still hides for fullscreen video.
- The island appears the moment an auto-hidden taskbar reveals, instead of
  being clipped and lagging behind for a moment.
- Opening windows or changing unrelated settings no longer makes the island
  stutter: the checks that used to run on every window open and every
  settings write are now limited to the cases that actually matter.

### Changed

- Every card now lays out inside one shared content rectangle — Music,
  Timer, Call, Shelf, Clipboard and the output sheet share the same margins
  and gaps, and idle and empty states keep the same layout, dimmed.
- The Music card is refreshed: a soft album-colour glow behind a larger
  album-art tile, the title over the artist and the source app, an output
  button showing the device name, a wavy progress bar with elapsed and
  remaining times, and centred transport controls. "Nothing playing" keeps
  the whole layout visible but dimmed, with the output button still active.
- The Timer card is refreshed: a stepper for any time with hold-to-repeat,
  presets for 5, 15 and 30 minutes (the matching one highlights) and a
  full-width Start; the running view keeps the same shell, with a wavy bar
  over the time left and Pause/Resume, −1 min, +1 min and Stop controls.
- The Call card uses the same three rows in every state — header, box and
  button row — with three exactly equal Hold / End call / Mute buttons, or
  Decline / Answer for an incoming call. Hold and Mute only show their active
  state once Phone Link itself confirms it, so the card never fakes a state.
- The output sheet is restyled onto the shared grid: same slide-up behaviour
  inside the fixed card, a clearer header and rows, and the behaviour
  unchanged from 0.9.0.
- Shelf and Clipboard were kept as built and re-checked against the shared
  grid: their toolbars, the equal-tile grid and the clipboard filters over
  the last 30 items align with the other cards.

## 0.10.0 (2026-11-16)

### Added

- New icons for the Call card: a hang-up handset, headphones, a chevron and a
  phone-with-device glyph.

### Changed

- The activity rail on the left is slimmer, which gives the content column
  more room; shelf tiles, convert options and the music chip all widen with
  it.
- The Call card uses three equal rows in every state: a header with the
  caller and the state word, a connected box showing the device name over its
  meta line with signal bars and an in-box Output button that opens the
  call-audio output sheet inside the card (the card never resizes), and an
  action row of three equal Hold / End call / Mute buttons — Decline /
  Answer for an incoming call, "Open Phone Link" when idle.
- Hold is honest: the control stays disabled with "Hold isn't available for
  this call" until Phone Link's own Hold button has been seen for this call,
  "On hold" appears only once Phone Link confirms a Resume button exists, and
  the state is dropped the moment the call ends. A held call shows in amber.

## 0.9.0 (2026-11-15)

### Added

- An output picker: a chip showing the current device sits at the end of the
  music controls and between Mute and End on the Call card, and opens a sheet
  that slides up inside the card (which never resizes). The music list shows
  every output device plus "Cast to a device…"; the call list adds Phone,
  which hands the call over to Phone Link. Choosing a device sets it as the
  Windows default for playback and calls, the list refreshes when devices
  appear or the default changes, and if a change fails, Windows sound
  settings opens instead.
- Music shows two lines: the title over the artist and the source app
  (browsers report the page, e.g. YouTube Music, Spotify, Chrome), which
  frees space for the wavy progress bar, the controls and the output chip.
- The Timer's preset buttons are replaced by a stepper: minus, a large
  MM:SS time and plus (1 to 180 minutes, default 15) with hold-to-repeat,
  and a full-width Start. The running view keeps the same card height, so the
  card never resizes when a countdown starts; the pill shows the time left
  and pulses when it ends.
- The card now morphs out of the pill when it opens and eases away when it
  closes, with the content fading in just after. It is laid out at its final
  size throughout, so nothing re-flows mid-open, and clicks around a
  half-open card land where they should. The progress wave travels faster
  and its rows are taller, so the thumb sits inside its own row.
- The installers are split: the core setup contains only the app's own
  files, so the artifact that gets code-signed carries no third-party code,
  while the optional Converters pack carries the conversion engines. The
  tray's "Manage engines…" entry prefers the pack.
- The core installer ships no third-party code and every Rust dependency is
  OSI-approved; the one item whose terms cannot be verified from the file
  alone (Tesseract's language data) stays in the pack, recorded in the
  third-party licences file.

### Changed

- Calls come from four honest sources behind one state machine, with Answer,
  Decline and End driven through Phone Link itself or an honest fallback
  message instead of a demo state, and an optional diagnostic log that masks
  phone numbers.
- Copied image files are classified by content, so they land in the Images
  filter with a thumbnail and a file badge instead of being filed as plain
  text.
- Tooltips flip to the left of their control when they would run past the
  right edge of the screen, so rail and right-hand controls keep their copy
  on screen.

## 0.8.0 (2026-11-11)

### Added

- Clipboard history, a fifth activity: it captures text, links, code,
  colours, images and file lists through the real clipboard listener and
  keeps an encrypted, local-only history. Rows show their type, images get
  thumbnails, an optional line names the app the capture came from, and a
  short hover preview replaces the generic row tooltip. Captures expire after
  7 days, the history keeps the last 30 entries, and the pill shows a
  transient +N badge for the batch that just landed.
- The Convert card: eight source kinds (PDF, Word, spreadsheet,
  presentation, image, audio/video, text, archive) with tabs for Convert to,
  Optimize, Edit, Extract text, PDF tools, Extract and Combine. Four local
  engines join FFmpeg, Pandoc and Tesseract — LibreOffice, Poppler, qpdf and
  Ghostscript. Multi-step jobs run with progress and cancellation, deliver
  collision-safe output and never delete or overwrite the original; batch
  jobs cover image/PDF merge, ZIP create and extract, batch convert, resize,
  compress and metadata stripping, and CSV to JSON. Options that need more
  input are dimmed with a tooltip explaining what is missing.
- Honest Phone Link call handling: the Call activity derives its state
  offline from the Phone Link package — not installed, not signed in, phone
  not connected or available. When the phone cannot be used, the card is a
  single muted icon whose tooltip names the missing condition — no fake
  signal bars and no controls with nothing to drive them. A live call keeps
  its ticking clock, real microphone and speaker mute, and top priority on
  the pill; clicking the pill opens the card, and the idle "Open Phone Link"
  button launches the real app.
- The pill resolves the highest-priority live state on its own — live call,
  finished timer, music, running timer, clipboard capture, shelf, idle — and
  an open card is never yanked away by a background change. Call, timer and
  music clocks tick only while their state is on screen.
- Installer engine components: Setup offers each engine as a sized
  component (Core required, then FFmpeg, Pandoc, Tesseract with languages,
  Poppler, qpdf, Ghostscript and LibreOffice) and engines can be added or
  removed later from the tray's "Manage engines…" flow. Only ticked engines
  are copied, a scripted `/COMPONENTS` list wins over the remembered
  selection, and uninstall removes the app but keeps the user's data folders.
- The third-party notices file ships with every install and lists all seven
  engines with version, licence and source, including the FFmpeg GPL-3.0
  build note, per-language tessdata licensing and Ghostscript's Affero GPL
  version 3.

### Changed

- All three cards now share one content column instead of their own
  padding, so their spacing lines up.
- The compact pill and the cards' leading tiles use the four activity
  identity icons instead of flat accent tiles; music still shows the real
  album cover when the session provides one.
- Tooltips appear after a short delay (immediately for a neighbouring
  control), flip to the left of their control when they would clip the screen
  edge, and cover the new rail, option, row-action and timer targets.
- The open card owns the wheel: only the shelf and clipboard lists scroll,
  and other wheel turns over an open card do nothing.
- LibreOffice is unticked on every fresh install because it is the largest
  engine; the tray menu can open the engine maintenance flow, and upgrading
  keeps the user's existing engine selection.

Notes for this release: Office conversions go through LibreOffice, so
complex layouts can differ — the affected tiles say "via LibreOffice ·
layout may differ"; call control needs a linked Phone Link phone, and release
builds ship no call simulator; the installer is unsigned, so Windows
SmartScreen may warn on first run; a live display-scaling change is picked up
after an app restart; and the app stays fully offline, hiding tiles whose
engine is missing.
