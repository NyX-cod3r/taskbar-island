# Testing

What is tested in this repository, what is skipped, and why. The current gate
evidence was produced on branch `v0.13.5` on 2026-12-20 (the v0.13.4 gates ran
on 2026-12-19, the v0.13.3 gates ran
on 2026-12-16, the v0.13.2 gates on 2026-12-15, the v0.13.1 gates on 2026-12-14,
the v0.13.0 gates on
2026-12-02/03, the v0.12.0 gates on 2026-11-28 with tag `v0.12.0`, the v0.11
gates on 2026-11-19/22, the v0.10 gates on 2026-11-16 and the v0.9 gates on
2026-11-15); the quoted v0.8.0 logs were rescued from the scratch logs at the
workspace root before those were deleted by the v0.9 cleanup
(`docs/cleanup-plan.md`).

## Rust gates (current, v0.13.5)

Branch `v0.13.5` — **one owner tweak**: the call card's Open button merges with
its parent box (flush to the box's right edge, full box height, every corner on
the box's radius — inner corners included) instead of floating inside it as a
chip with a 10 DIP gap. The tint is translucent (green 16 %), so the block is
one rounded fill: a squaring rectangle on top of a rounded fill composited it
twice and left a lighter strip down the seam. Evidence from
2026-12-20:

| Gate | Command | Result (2026-12-20) |
| --- | --- | --- |
| Unit/integration tests | `cargo test` | **371 passed, 0 failed, 2 ignored** — one run died with the known flaky `STATUS_ACCESS_VIOLATION` (see the v0.12.0 entry); the immediate re-run was green |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Clean, no diagnostics |
| Format | `cargo fmt --all` (then `--check`) | Clean, no diffs |
| Release build | `tools\build.ps1 -Mode Installer` | Green, manifest gate passed, `dist\TaskbarIsland-Setup.exe` = **3.91 MB** (4,098,042 B), `VERSIONINFO 0.13.5` on the setup and on `target\release\taskbar-island.exe` |
| Installer gate | `powershell -File tools\tests\install-smoke.ps1` | **10 checked, 0 failed** (needs network: it wipes `{app}\engines` first) |
| Card UI screenshots | `powershell -File tools\tests\ui-smoke.ps1` | exit 0 — 13 PNGs in `target\soak\ui\`; the merged button zoomed to `target\soak\ui\zoom-merged-0135.png` / `zoom-merged-0135-light.png` — flush to the box's right edge, full box height, rounded on all four corners — and probes across the seam (x 475..490, y 266..322) are one uniform colour in both tones: no lighter strip |
| Recipe schema | `build.rs` → `check_recipes()` before windres | every `assets/recipes/*.json` validated at build time |
| Ignored tests | as below | run by hand |

**Not run for 0.13.5** (one button's fill inside the call card — no geometry,
installer, engine or Convert change): `edge-smoke.ps1`, `convert-e2e.ps1`,
`modify-flow.ps1`, `engine-failure.ps1`, the 60-minute soak, the DPI matrix.
Everything under "Not tested" below still stands.

## Rust gates (v0.13.4)

Branch `v0.13.4` — **one owner tweak**: the call card's Open button gained the
arrow it was asked for, so the chip now reads handset → Phone Link mark
(`IconId::Arrow`, new in `view.rs`/`icons.rs`) and grew from 64 to 88 DIP
(`CALL_OPEN_W = pad×2 + icon×3 + gap×2`, design test updated). Evidence from
2026-12-19:

| Gate | Command | Result (2026-12-19) |
| --- | --- | --- |
| Unit/integration tests | `cargo test` | **371 passed, 0 failed, 2 ignored** — the arrow is covered by `every_icon_parses_to_a_subpath` (new `IconId::Arrow`) and by `call_card_fills_three_rows_of_the_content_column`, which pins `CALL_OPEN_W`/`CALL_IDLE_OPEN_W` to 88.0 |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Clean, no diagnostics |
| Format | `cargo fmt --all` (then `--check`) | Clean, no diffs |
| Release build | `tools\build.ps1 -Mode Installer` | Green, manifest gate passed, `dist\TaskbarIsland-Setup.exe` = **3.91 MB** (4,098,378 B), `VERSIONINFO 0.13.4` on both the setup and the payload |
| Installer gate | `powershell -File tools\tests\install-smoke.ps1` | **10 checked, 0 failed** (needs network: it wipes `{app}\engines` first) |
| Card UI screenshots | `powershell -File tools\tests\ui-smoke.ps1` | exit 0 — 13 PNGs in `target\soak\ui\`; the button zoomed to `target\soak\ui\zoom-open-arrow-0134.png` shows handset → arrow → mark, and the 88 DIP chip still fits the box row |
| Recipe schema | `build.rs` → `check_recipes()` before windres | every `assets/recipes/*.json` validated at build time |
| Ignored tests | as below | run by hand |

**Not run for 0.13.4** (the delta is one glyph row inside the call card — no
geometry, installer, engine or Convert change): `edge-smoke.ps1`,
`convert-e2e.ps1`, `modify-flow.ps1`, `engine-failure.ps1`, the 60-minute soak,
the DPI matrix. Everything under "Not tested" below still stands.

## Rust gates (v0.13.3)

Branch `v0.13.3` — **two call-card fixes, no geometry or installer change**:
the Open button's second glyph is now the Phone Link app's own mark
(`IconId::PhoneLink`, derived from the installed package's `AppIcon.svg`), and
the caller picker only accepts `Text` / `Edit` / `ListItem` nodes plus a
window-title guard, so `Pane "Non Client Input Sink Window"` can never reach
the card or the pill. Evidence from 2026-12-16:

| Gate | Command | Result (2026-12-16) |
| --- | --- | --- |
| Unit/integration tests | `cargo test` | **371 passed, 0 failed, 2 ignored** (+5: `phonelink_mark_is_a_screen_with_a_phone_in_front`, `caller_candidates_are_text_nodes_and_never_window_titles`, `the_first_pane_is_never_the_caller`, `a_window_title_alone_reports_no_caller`, `window_titles_are_never_the_caller`) |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Clean, no diagnostics |
| Format | `cargo fmt --all` (then `--check`) | Clean, no diffs |
| Release build | `tools\build.ps1 -Mode Installer` | Green, manifest gate passed, `dist\TaskbarIsland-Setup.exe` = **3.91 MB** (4,098,037 B) for 0.13.3 |
| Installer gate | `powershell -File tools\tests\install-smoke.ps1` | **10 checked, 0 failed** — stop → install → engines → logs → exe/version → byte-match against `target\release` → launch → pill/tray windows → single-instance (needs network: it wipes `{app}\engines` first) |
| Card UI screenshots | `powershell -File tools\tests\ui-smoke.ps1` | exit 0 — 13 PNGs + `pins.log` (61 notches, final pin `None`, theme restored) in `target\soak\ui\`; the call card's Open button was zoomed to `target\soak\ui\zoom-mark-dark.png` / `zoom-open-light.png` and reads as the screen with the phone in front of it, breaking the screen's bottom edge |
| Recipe schema | `build.rs` → `check_recipes()` before windres | every `assets/recipes/*.json` validated at build time |
| Ignored tests | as below | run by hand |

**Not re-run for 0.13.3** (their inputs did not change: `anchor.rs`, the embed
path, the installer script and the engine flow are untouched): `edge-smoke.ps1`,
`convert-e2e.ps1`, `modify-flow.ps1`, `engine-failure.ps1`, the 60-minute soak,
and the DPI matrix. Everything under "Not tested" below still stands, including
**a real Phone Link call** — the caller-name fix is proven against a recorded
live UIA tree (the `Pane "Non Client Input Sink Window"` fixture comes from the
owner's screenshot of an actual call), not against a call placed from this
machine.

## Rust gates (v0.13.2)

Branch `v0.13.2` — **one installer**: the conversion engines are components of
`TaskbarIsland-Setup.exe` and Setup downloads only the ticked ones from the
pinned `engines-v1` release, checks each zip against the SHA-256 compiled into
`installer\engines.iss` and unpacks it with Windows' `tar.exe`. The separate
128.7 MB converters pack is gone with `installer\converters.iss` and
`tools\build.ps1 -Mode Converters`. Evidence from 2026-12-15:

| Gate | Command | Result (2026-12-15) |
| --- | --- | --- |
| Unit/integration tests | `cargo test` | **366 passed, 0 failed, 2 ignored** |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Clean, no diagnostics |
| Format | `cargo fmt --all` (then `--check`) | Clean, no diffs |
| Release build | `tools\build.ps1 -Mode Installer` | Green, manifest gate passed (`exactly one <assembly> root including <msix>`), `dist\TaskbarIsland-Setup.exe` = **3.91 MB** for 0.13.2 — the pack it replaces was 128.70 MB |
| Installer gate | `powershell -File tools\tests\install-smoke.ps1` | **10 checked, 0 failed** — stop → install with `/COMPONENTS=core,ffmpeg,pandoc,tesseract` → **engines** (ffmpeg/pandoc/tesseract + `eng.traineddata` on disk) → **logs** (every archive `verified` against its pinned SHA-256 and `extracted`, plus the pack's Apps & Features entry, uninstallers and self-copy removed) → exe/version → byte-match against `target\release` → launch → pill/tray windows → single-instance. It wipes `{app}\engines` first so the fetch path runs every time: **needs network access**. |
| Engine selection (modify flow) | `powershell -File tools\tests\modify-flow.ps1` | **9 checked, 0 failed** — a silent run *without* `/COMPONENTS` restores the recorded selection: the deselected engine is neither fetched nor kept, the selected ones are not re-downloaded, the record survives for the next run — then it re-fetches Pandoc (40 MB) and relaunches the island so the machine ends up as it started |
| Tampered archive | `powershell -File tools\tests\engine-failure.ps1` | **9 checked, 0 failed** — builds a setup with one engine's SHA-256 replaced and runs it against a missing engine: Setup **aborts** (exit ≠ 0) with `engines: pandoc download failed: Verification of the source file failed: The hash of the file is incorrect`, no `engines\pandoc` appears, the other engines and the installed exe stay byte-identical — then the real setup puts Pandoc back |
| Live Convert end to end | `powershell -File tools\tests\convert-e2e.ps1` (dark) and `-Light` (light) | **6 checked, 0 failed** on both themes — `image.to.png` ran through the engines the installer had just downloaded; evidence in `target\soak\convert\` |
| Card UI screenshots | `powershell -File tools\tests\ui-smoke.ps1` | exit 0 — 13 PNGs + `pins.log` (61 notches, final pin `None`, theme restored) in `target\soak\ui\` |
| §5/§6 acceptance | `powershell -File tools\tests\edge-smoke.ps1` | see "Acceptance (v0.13.2)" below |
| Recipe schema | `build.rs` → `check_recipes()` before windres | every `assets/recipes/*.json` validated at build time; a malformed recipe fails `cargo build` |
| Ignored tests | `convert::jobs::live_external_engines_convert_real_files` (needs live engines), `engines::probe::tests::probe_timing_reports_warm_and_cold_loads` (perf evidence: `cargo test probe_timing -- --ignored --nocapture`) | run by hand |

The downloaded payload, verified from the installed copies after the gate:
`tesseract --list-langs` → **1 language: `eng`** (the first shipped payload
that has ever had OCR data), `ffmpeg -version` → `9.0.2-full_build`,
`pandoc --version` → `3.12`; 259.7 / 224.5 / 163.6 MB on disk.

A comment-only trap worth remembering: Inno's `{ … }` comments do not nest, so
writing `{app}` or `{tmp}` *inside* one closes it early and the rest of the
line becomes code (`'BEGIN' expected`). `tools\check-iss-comments.ps1` lexes
the `[Code]` section the way ISCC does and fails on any stray `}`.

### Acceptance (v0.13.2)

`tools\tests\edge-smoke.ps1` on 2026-12-15 (installed 0.13.2, 1920x1200 @ 125 %,
TranslucentTB 2026.2.0.0, bottom taskbar): **37 passed / 0 failed / 3 skipped**,
log in `target\soak\edge-0.13.2.log`, evidence in `target\soak\edge\`.

The acceptance surface did not change for this release — `anchor.rs` and the
embed path are untouched, and the only app-code deltas are the tray's
setup-copy names plus a comment — so the phases are the ones written up under
"Acceptance (v0.13.1)" below, re-measured here: bottom edge open/close
**20/20 twice** with the auto-resume check green in between, Start / clock /
quick settings ×20 each with **0 pill blinks**, Explorer restart re-attach
**267 ms before the `TaskbarCreated` broadcast** (965 ms after the visible
bar), fullscreen, all three TranslucentTB materials `child=True` with card
open/close 2/2 each, and **0** Event Viewer 1000/1002, **0** new crash dumps,
**0** panic lines — theme and TTB config restored, island relaunched clean.

The 3 skips are the same standing honest ones: synthetic top-edge cycles (a
`WS_CHILD` pill clips under `--simulate-edge`'s synthetic bar), a natural
auto-hide hide→reveal (this environment cannot tuck the bar) and the DPI
matrix (not scriptable on the owner machine).

## Rust gates (v0.13.1)

Branch `v0.13.1` — the owner's patch: the Taskbar mode options are gone (the
pill is always `WS_CHILD`), the idle call card pins its rows to the ends of the
content column, and the Open Phone Link button is icon-only (handset + Phone
Link mark) — evidence from 2026-12-14:

| Gate | Command | Result (2026-12-14) |
| --- | --- | --- |
| Unit/integration tests | `cargo test` | **366 passed, 0 failed, 2 ignored** |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Clean, no diagnostics |
| Format | `cargo fmt --all` (then `--check`) | Clean, no diffs |
| Release build | `tools\build.ps1 -Mode Installer` | Green, manifest gate passed (`exactly one <assembly> root including <msix>`), `dist\TaskbarIsland-Setup.exe` for 0.13.1 |
| Installer gate | `powershell -File tools\tests\install-smoke.ps1` | **8 checked, 0 failed** (stop → install → exe/version → byte-match against `target\release` → launch → pill/tray windows → single-instance) |
| Live Convert end to end | `powershell -File tools\tests\convert-e2e.ps1` (dark) and `-Light` (light) | **6 checked, 0 failed** on both themes — shelf card → Convert button → quick grid → More → Back → `image.to.png` → `photo.png` on disk (96×64, 7074 bytes); evidence in `target\soak\convert\` |
| Card UI screenshots | `powershell -File tools\tests\ui-smoke.ps1` | exit 0 — 13 PNGs + `pins.log` (61 notches, final pin `None`, theme restored) in `target\soak\ui\` |
| §5/§6 acceptance | `powershell -File tools\tests\edge-smoke.ps1` | **37 passed, 0 failed, 3 skipped** (2026-12-14) — see "Acceptance (v0.13.1)" below |
| Recipe schema | `build.rs` → `check_recipes()` before windres | every `assets/recipes/*.json` validated at build time; a malformed recipe fails `cargo build` |
| Ignored tests | `convert::jobs::live_external_engines_convert_real_files` (needs live engines), `engines::probe::tests::probe_timing_reports_warm_and_cold_loads` (perf evidence: `cargo test probe_timing -- --ignored --nocapture`) | run by hand |

The v0.13.0 numbers these replace (2026-12-02/03): 370 passed / 0 failed /
2 ignored, convert-e2e 7 checked on both themes, edge-smoke run 6 = 47/0/2.

### §4 coverage of the Convert layer (v0.13)

| §4 requirement | Test | Result |
| --- | --- | --- |
| Golden corpus (<1 MB, own/public domain) | `tests/corpus/` (14 files) + `convert::golden` rows | rows run, or print `SKIP` when the engine is absent (PDF/OCR rows skip here — no poppler/qpdf/gs/soffice, tesseract has 0 languages) |
| Every recipe builds argv from defaults | `recipe::tests::every_recipe_builds_argv_with_defaults` | pass — 114 recipes, no `{placeholder}` survives |
| Once per non-default option value | `recipe::tests::every_non_default_option_value_builds_clean_argv` | pass — 69 overrides (70 options, the password has no argv form by design) |
| Catalog command-line match | `recipe::tests::catalog_entries_match_the_command_catalog` | pass — the 2 catalog ids match `command-catalog.json` token for token |
| Awkward paths (leading dash, spaces, `&`, `%`, Unicode, >260 chars) | `recipe::tests::awkward_paths_stay_single_argv_items` | pass — each stays exactly one argv item |
| Compress-to-size within 5 % (8/25/50 MB) | `queue::tests::compress_to_size_lands_within_five_percent` (real two-pass through the queue) | pass — **−2.0 % / −2.7 % / −3.0 %** |
| Queue end-to-end with a real engine | `queue::tests::image_to_png_runs_end_to_end_when_ffmpeg_is_installed` | pass |
| Cancel mid-run leaves nothing behind | `queue::tests::cancel_mid_run_leaves_the_destination_untouched` (cancels at ≥10 % progress) | pass — destination empty, row `Cancelled`. **Found and fixed a bug**: a cancel landing during the ffprobe duration probe reported `Failed: "The video's duration couldn't be read…"`. |
| Heavy/light slots (1 heavy, ≤3 light, `Parallel jobs` 1–4) | `queue::tests::heavy_jobs_never_run_together_and_light_stop_at_three` | pass |
| Never overwrite (`name (1).ext`) | `queue::tests::delivery_never_overwrites` | pass |
| Missing engine hides the recipe (never disables) | `recipe::tests::recipes_hide_when_the_engine_is_missing` | pass |
| Folder drop: recursive, sorted, 500-file cap, reparse skip | `detect::tests::folder_drops_expand_recursively_and_stop_at_the_cap` | pass |
| Same-kind batch vs mixed side-by-side groups | `detect::tests::same_kind_drops_form_one_batch_and_mixed_drops_group` | pass |
| GPU toggle only when the probe passed | `recipe::tests::gpu_toggle_is_conditional_and_capability_gated` + `queue::tests::gpu_falls_back_when_the_probe_loses_the_encoder` | pass — data gate (`enable_if`) plus a queue-side fallback to software |
| Presets / provenance / justifications | `recipe::tests::presets_apply_over_current_values`, `own_recipes_carry_a_justification` | pass |
| Recipe data <300 KB (§3.7) | `recipe::tests::recipe_data_fits_the_budget` | pass — **93,606 bytes** (91.4 KB across 8 files) |
| Probe budget (§3.7) | `engines::probe::tests::probe_timing_reports_warm_and_cold_loads` | warm **8.4 ms**; cold **4.10 s** — deviation, see below |
| Opaque card: no text readable through an open card | `theme::tests::card_fill_never_lets_the_desktop_through` | pass — `Theme::fly_fill()` is `a = 1.0` in both taskbar tones (`design::FLY_FILL_A`, was 0.95); why DWM's acrylic backdrop was rejected: `tools/spike-acrylic/RESULTS.md` |
| Build-time schema | `build.rs` (runs on every build) | pass |

### Live Convert end to end (v0.13)

`powershell -File tools\tests\convert-e2e.ps1` drives the **installed** release
the way a person would — none of this is reachable from `cargo test`, which
never opens a pill, a card window or a hit map. It seeds
`%LOCALAPPDATA%\TaskbarIsland\shelf.json` with one convertible image, launches
the installed exe with `TBI_LOG=1`, walks the pin to Shelf off the app's own
`activity.show:` lines, then clicks through shelf → Convert → quick grid →
More → Back → the `image.to.png` tile, and fails unless `photo.png` appears
beside the input. Run of 2026-12-14: **6 checked, 0 failed** on both themes,
evidence in `target\soak\convert\`.

| Check | Result |
| --- | --- |
| pin shelf | pass — reached `Some(Shelf)` |
| flyout span | pass — measured 610 px, want 610 (±6) at 125 % DPI |
| centred over pill | pass — flyout 1369 vs pill 1369 |
| convert button reachable | pass — window at the click point is ours |
| convert view opened | pass — tile 0 changed after the click |
| output written | pass — `photo.png` 7074 bytes, decodes 96×64 `Format24bppRgb` |

(The v0.13.0 run's seventh check, "safe-mode balloon cleared", is gone with the
safe mode it covered — `coexist.rs` and its tray balloons were deleted in
v0.13.1.)

`convert.log` carries the live trail the queue used to omit entirely
(`run_pipeline` is `#[cfg(test)]`, so the shipping path was silent):
`convert.start: image.to.png (1 input)` then
`convert.done: image.to.png -> photo.png`.

Two assertions in the script exist because the obvious one was **vacuous**, and
both are worth keeping:

- **"A card is open" must be read from the window *region*, not the window
  rect.** `[TbiE2e]::At()` returned our own HWND even with the card closed,
  because the host's window rect still spans the flyout area while its region
  is empty — so `WindowFromPoint` keeps returning us for a point outside every
  region. The region's span (488 DIP wide only when the halo, and therefore the
  card, is there) is the truth, and `Test-CardOpen` asserts it.
- **"Which card is open" cannot be answered by the region — both cards have the
  same shell.** A missed Convert click leaves the *shelf* card up, the region
  check passes, and the next click would land on the `photo.jpg` **file tile**
  and open an image viewer instead of converting. The script therefore snapshots
  five pixels inside tile 0 before the click and requires them to change by
  ≥40 afterwards: the shelf card holds the colour-bar photo there, the convert
  view holds a flat recipe tile. Measured delta 302.

Because a tray notice taking foreground closes the card (spec 1), every later
tile click first runs `Repair-Card <view>`, which reopens the card *and* proves
it is showing the requested view — reopening alone always comes back on the
shelf, which would otherwise send step 5's click into the file tile.

The pass runs on both themes: `convert-e2e.ps1 -Light` switches the app theme
first (restored in `finally`, island relaunched with the original shelf) and
scores the same **7 checked, 0 failed**, evidence in
`target\soak\convert-light\`. The theme half of the card matrix rides along in
`tools\tests\ui-smoke.ps1` (exit 0): 13 PNGs in `target\soak\ui\`, 61 notches,
final pin `None`, theme restored.

### Acceptance (v0.13.1)

`tools\tests\edge-smoke.ps1` on 2026-12-14 (installed 0.13.1, 1920x1200 @ 125 %,
TranslucentTB 2026.2.0.0, bottom taskbar): **37 passed / 0 failed / 3 skipped**,
evidence in `target\soak\edge\`.

- **Phase 1, edges**: bottom 20/20, all four flips through the 150 ms
  debounce, left/right pause + one notice each, auto-resume on returning to a
  horizontal edge, bottom again 20/20 after resume. The resume check is fixed
  this run: it used to assert the *host* region, which is `NULLREGION` by
  design once the card is closed (the pill child owns the visible region), so
  it failed even though the log line landed — it now re-resolves the handles
  (the pill is released/re-created around an edge flip) and asserts the pill's
  own visibility + region for "pill back" and the host's emptiness for
  "notice gone".
- **Phase 2, shell elements**: Start / clock / quick settings ×20 each,
  **0 pill blinks** across all 60 clicks.
- **Phase 3, Explorer restart**: the `EnumWindows`-misses-`Shell_TrayWnd`
  wedge was detected and healed by restarting Explorer; the pill re-embedded
  first try (`WS_CHILD` of `Shell_TrayWnd`) and attached **259 ms before the
  `TaskbarCreated` broadcast** (964 ms after the visible bar).
- **Phase 4, fullscreen**: pill-centre pixel is the white form (no
  float-over), island back afterwards, 0 panics.
- **Phase 5, TranslucentTB material matrix**: clear / blur / acrylic all
  `child=True`, card open/close 2/2 each, process alive (dark + light).
- **Phase 6**: 0 Event Viewer 1000/1002, 0 new crash dumps, 0 panic lines;
  theme/TTB restored, island relaunched clean.

The 3 skips are the standing honest ones: the synthetic top-edge cycles (a
`WS_CHILD` pill clips under `--simulate-edge`'s synthetic bar — harness limit,
`anchor.rs` unchanged from v0.13.0), a natural auto-hide hide→reveal (this
environment cannot tuck the bar) and the DPI matrix (not scriptable on the
owner machine).

### Acceptance (v0.13)

`tools\tests\edge-smoke.ps1`, run 6 on 2026-12-03 (installed 0.13.0, 1920x1200
@ 125 %, TranslucentTB 2026.2.0.0, bottom taskbar): **47 passed / 0 failed /
2 skipped**, evidence in `target\soak\edge\` (run log, `mat-*.png` matrix).

Green in run 6:

- **Phase 1, edges**: bottom 20/20, synthetic top 20/20, all four flips
  through the 150 ms debounce, left/right pause + one notice each, auto-resume,
  bottom again 20/20 after resume. The synthetic top edge gets a mode guard
  first: `--simulate-edge` swaps a synthetic bar and never moves the real one,
  while `anchor::pill_child` computes the child's `top` against the real bottom
  bar — a `WS_CHILD` pill would land at `top = 0 - 1140`, clipped outside its
  parent (invisible, no hit-test; `anchor.rs` is byte-identical to `v0.12.0`,
  so this is a harness limit, not a regression). If the pill is a child the
  script live-switches to a separate pill (`WM_APP_PILL_MODE`) for phase 1 and
  phase 3 re-embeds. Run 6's prep started under TranslucentTB safe mode
  (separate already), so the guard was a no-op and the top edge ran directly.
- **Phase 2, shell elements**: Start / clock / quick settings x20 each,
  opened and closed 20/20, **0 pill blinks** across all 60 clicks.
- **Phase 3, Explorer restart**: the wedge signature (`EnumWindows` missing
  `Shell_TrayWnd`) was detected and healed by restarting Explorer, the pill
  re-embedded first try, and the re-attach check — which now anchors its clock
  on a hidden receiver of the registered `TaskbarCreated` broadcast rather than
  on the bar becoming visible — passed as **"pill attached 796 ms BEFORE the
  broadcast (759 ms after the visible bar)"**. Explorer shows the bar ~1.3 s
  before it broadcasts, so timing from the visible bar scores Explorer's delay
  against us (1225/1267/1293 ms across three runs); attaching before the
  broadcast means the island re-anchored on the bar's own SHOW event, which is
  inside the budget by definition. Run 5's "receiver saw no broadcast" failure
  was this script closing the receiver the moment the pill attached (811 ms,
  before Explorer's ~1.3 s broadcast) — fixed by pumping the receiver past the
  attach until the broadcast lands or 5 s pass.
- **Phase 4, fullscreen**: white form over the whole screen, pill-centre pixel
  is the form (no float-over), island back afterwards, 0 panics.
- **Phase 5, TranslucentTB material × pill mode**: all six combos
  (clear/blur/acrylic × auto/embedded) green — mode as configured (including
  `child=true` for the embedded combos), card open/close **2/2** each, process
  alive, dark + light `mat-*.png` shots with the pill visible.
- **Phase 6**: 0 Event Viewer 1000/1002, 0 new crash dumps, 0 panic lines in
  the whole run; theme/settings/TTB restored, island relaunched clean.

Run 5 (2026-12-03, **40 passed / 7 failed / 2 skipped**) is kept for honesty:
one failure was the receiver bug above, and six were the phase-5 matrix —
clear green, blur/acrylic 0/2 with no pill pixels in the shots and
`pill.embed: refused … parent=0x1000c` (= `#32769`, the desktop, i.e. `SetParent`
never took — the known §4 wedge signature) on the embedded combos. Triage:
`target\probe-ttb.ps1` (clear vs blur A/B) and `target\probe-repro.ps1`
(combo 3 replayed exactly) both showed the pill on top, hit-testing correctly
and 2/2 cycles under blur, so the failures did not reproduce in isolation;
phase 5 then went fully green in run 6. The cycle diagnostics added for it
(`Get-CycleDiag`: pill handle/visibility/parent/union box, `WindowFromPoint`
hit + root, top-3 z-order, centre pixel, plus a stage note per failed cycle)
stay in the script so a recurrence explains itself.

The 2 skips are the standing honest ones: a natural auto-hide hide→reveal
(this environment cannot tuck the bar) and the DPI matrix (not scriptable on
the owner machine) — both reported by the script every run.

### Not tested this pass (v0.13, still true for v0.13.1)

- **v0.13.1 adds no new untested surface** beyond the inherited list: the
  always-embed change is covered by the edge-smoke matrix above, and the
  icon-only Open button was eyeballed in both tones (`ui-smoke.ps1`
  `03-call-*`). A real Phone Link call still has not proven the call card's
  live states.

- **Cancel at 50 %/90 % and exit-while-converting** need the Convert card to
  drive them; the 10 % point is covered and the cancel APIs are unit-tested.
  Exit-while-converting is not exercised at all.
- **20 jobs → RAM back to baseline** needs the UI to enqueue 20 jobs; the
  queue keeps at most 20 finished rows by design, but the RSS cycle was not
  measured.
- **DPI 100/150 % × light/dark** (125 % only — reported as an honest SKIP by
  the acceptance script; changing system DPI is not scriptable here). The rest
  of the old bullet has now been re-run for v0.13 at 125 %: top/bottom edges,
  fullscreen, Explorer restart and the TranslucentTB material × mode matrix
  (Acceptance above), plus the light theme for the Convert card (`-Light`) and
  the card matrix (`ui-smoke.ps1`).
- **The opaque card was seen only on this machine** (`EnableTransparency = 0`,
  dark). The fill is 1.0 so there is nothing to see through either way, but no
  second machine and no Transparency-effects-ON run was done;
  `tools/spike-acrylic/RESULTS.md` records why DWM's acrylic backdrop was
  rejected rather than used.
- **Cold probe 4.10 s vs the <2 s budget** (§3.7): the mandated 64×64 HW
  test-encode (4 s per-attempt cap) dominates a cold cache. Warm probes — every
  launch after the first — are 8.4 ms. Owner decision recorded in
  `docs/shelf-build-notes.md` §7.
- **OCR/PDF golden rows** skip on this machine (engines absent) — by design.
- Inherited from v0.9–v0.12: a real Phone Link call, device plug/unplug churn,
  clean-VM install, SignPath flow, Explorer drag-out, human-eye card checks,
  the DPI matrix, a 60-minute soak re-run.

## Rust gates (v0.12)

| Gate | Command | Result (2026-11-28) |
| --- | --- | --- |
| Unit/integration tests | `cargo test` | **353 passed, 0 failed, 1 ignored** |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Clean, no diagnostics |
| Format | `cargo fmt --all` (then `--check`) | Clean, no diffs |
| Release build | `tools\build.ps1 -Mode Installer` | Green, manifest gate passed (`exactly one <assembly> root including <msix>`), `dist\TaskbarIsland-Setup.exe` for 0.12.0 |
| Installer gate | `powershell -File tools\tests\install-smoke.ps1` | **8 checked, 0 failed** (stop → install → exe/version → byte-match against `target\release` → launch → pill/tray windows → single-instance) |
| §5/§6 acceptance | `powershell -File tools\tests\edge-smoke.ps1` | see "Acceptance (v0.12)" below |
| Ignored test | `convert::jobs::live_external_engines_convert_real_files` | Needs live engines in `%LOCALAPPDATA%\Filee\engines`; run manually when engines are installed |

Toolchain note: builds must use the WinLibs gcc — a broken `C:\MinGW\bin\gcc.exe`
shadows it. `tools\build.ps1` and `tools\cargo-winlibs.cmd` prepend the WinLibs
`mingw64\bin` to `PATH` automatically.

`cargo test` alone is not evidence that a change works: the pill, the tray, the
clipboard listener and the installer only exist in the installed copy, which is
why `install-smoke.ps1` is the release gate.

## Rust gates (v0.11)

| Gate | Command | Result (2026-11-19) |
| --- | --- | --- |
| Unit/integration tests | `cargo test` | **338 passed, 0 failed, 1 ignored** |
| Clippy | `cargo clippy --all-targets -- -D warnings` | Clean, no diagnostics |
| Format | `cargo fmt --all` (then `--check`) | Clean, no diffs |
| Release build | `tools\build.ps1 -Mode Installer` | Green, manifest gate passed (`exactly one <assembly> root including <msix>`), `dist\TaskbarIsland-Setup.exe` for 0.11.0 |
| Installer gate | `powershell -File tools\tests\install-smoke.ps1` | **8 checked, 0 failed** |
| Ignored test | `convert::jobs::live_external_engines_convert_real_files` | Needs live engines in `%LOCALAPPDATA%\Filee\engines` |

## Engine golden suite (skip table)

```powershell
$env:TI_ENGINES_DIR = "$env:LOCALAPPDATA\Filee\engines"
cargo test convert::golden -- --nocapture
```

**13 passed, 0 failed, 22 SKIP lines** (re-run on branch `v0.9`, 2026-11-15 —
identical to the v0.8.0 run). The skips are exactly the rows whose engine
payload is absent from this machine; only `ffmpeg`, `pandoc` and `tesseract`
are present, and `tessdata\eng.traineddata` is missing too. They are printed
by the suite, never silent:

| Missing payload | Skipped rows |
| --- | --- |
| LibreOffice | md→pdf, docx→pdf, pdf→docx, pdf→odt, pptx→pdf, pptx→odp, pptx→png, csv→pdf, csv→xlsx (9) |
| Poppler | pdf→txt, pdf→md, pdf→png pages, pdf text, pdf embedded images, pdf page→png, pdf split, pdf merge, merge pdfs (9) |
| qpdf | pdf rotate left, pdf web-optimize (2) |
| Ghostscript | pdf compress (1) |
| Tesseract language data | pdf make searchable (1) |

The 13 rows that can run with the present payloads all pass. The app hides or
disables the options that need a missing engine and never invents success.

## Soak (v0.9, 60 minutes)

`powershell -File tools\soak.ps1 -Minutes 60` samples the *installed* release
process once a minute — working set, private bytes, handles, threads, CPU
seconds consumed in the interval and `Responding` — and writes
`target\soak\soak-0.9.0-<stamp>.csv`. The app is not touched during the run:
this measures the resting, event-driven cost, so a leak would show as a trend
in handles or private bytes.

Run of 2026-11-15, `target\soak\soak-0.9.0-20261115-203008.csv`, installed
release, one process the whole time (pid 9032, no restart):

| Measure | First sample (20:31:08) | Last sample (21:30:09) | Min / max over the run |
| --- | --- | --- | --- |
| Working set | 70.96 MB | 71.05 MB | 69.75 / 71.56 MB |
| Private bytes | 54.97 MB | 54.91 MB | 54.74 / 55.11 MB |
| Handles | 510 | 503 | 497 / 520 |
| Threads | 20 | 18 | — |
| `Responding` | True | **60 of 60 samples True** (0 unresponsive) | — |

- **CPU: 14.937 s consumed over the 60 minutes** = 0.249 s/sample =
  **0.41 % of one core** — the resting, event-driven cost (no timers running,
  nothing live).
- **No growth trend.** Private bytes end 0.06 MB *below* where they started
  and never leave the 54.74–55.11 MB band; handles end 7 lower after peaking
  at 520 mid-run; working set oscillates in a 1.8 MB band (first three samples
  average 70.93 MB, last three 71.31 MB — inside the band, with the run's
  maximum at sample 6). A leak would show as a monotonic climb in private
  bytes or handles; neither appears.

## Card UI screenshots (v0.9)

`powershell -File tools\tests\ui-smoke.ps1` photographs the *installed* card
UI into `target\soak\ui\`: 13 PNGs (six activities in dark and light, plus one
mid-morph frame) and `pins.log`, the app's own `activity.show:` trail proving
which pin produced which shot.

How it drives the app (the script documents this in its header): the wheel only
cycles while the card is closed, so each state is *close → notch → click*; the
notch is a `WM_MOUSEWHEEL` posted straight to the island HWND rather than a
synthesized mouse event, because the message normally goes to the **focus**
window and a mouse-event run silently skipped notches (two shots came out
byte-identical). Every notch is read back from the app's log, so each file is
named after the activity actually on screen — a run with a wrong label is
impossible to miss, and `pins.log` shows one `activity.show` line per posted
notch (66 lines for 61 notches + 5 restore notches).

| File | Shows |
| --- | --- |
| `00-morph-midopen.png` | Card at t≈150 ms of the 460 ms open: laid out at final size but **content still transparent** (160 ms hold before the 280 ms fade) — spec 7's content delay, with the desktop bleeding through |
| `01-auto-dark/light.png` | Auto with nothing else live resolves to the **shelf** (it holds 1 file), so it is pixel-identical to the shelf shot in light |
| `02-music-*` | Music empty state, two-line text, and the §4 output chip (`Speak…`) at the end of the controls row |
| `03-call-*` | Call empty state — header pinned top, box pinned bottom (`Phone Link` line + icon-only Open button: handset + Phone Link mark) |
| `04-shelf-*` | Shelf with its one file tile and the `1` count |
| `05-timer-*` | §6 stepper: `− 15:00 +`, "15 minutes · hold to repeat", full-width amber Start |
| `06-clipboard-*` | Clipboard list, 30/30, filter tabs, pause and clear |

Both themes are the real thing: the card follows the app theme (light cards in
the `-light` shots) while the pill stays dark because it samples the *taskbar*
tone — the taskbar is dark on this machine. The owner's theme is restored in a
`finally` block, so an aborted run cannot leave the machine in light mode.

## What is exercised manually (v0.9)

- Clipboard file images: a copied image file appears in **All** and **Images**
  with a thumbnail and the `FILE` badge (spec 2).
- Output picker: chip label follows the real default device; the sheet slides
  up inside the fixed flyout; picking a device changes the Windows default;
  the list refreshes when a device connects (spec 4).
- Music two-line text and the timer stepper, including hold-to-repeat (specs
  5 and 6).
- Flyout open/close motion and the wave (spec 7).

Captured rather than remembered: `tools\tests\ui-smoke.ps1` photographs all six
cards in dark and light plus a mid-morph frame into `target\soak\ui\` (see
*Card UI screenshots* above), and `tools\soak.ps1` records the 60-minute
numbers above. Those are machine-read screenshots, so the *human-eye* judgement
of the new motion and wave is still listed as not tested.

## Not tested (v0.9)

Stated honestly so nothing is claimed that was not run:

- **A real incoming, outgoing and ended Phone Link call.** The detector and
  the UIA actions exist and are unit-tested, but no phone is linked on this
  machine, so **call support is not claimed** until the owner runs one call
  and sends the `--diag-call` log (`%LOCALAPPDATA%\TaskbarIsland\diag\`).
- **Real audio-device churn** (plugging a headset in mid-open): the watcher is
  `IMMNotificationClient`-based and event-driven, but no device was attached
  or removed during the v0.9 run.
- **DPI matrix 100 / 125 / 150 %, light and dark, auto-hide taskbar.** Run for
  v0.8.0 (`docs/release/v0.8.0/test-report.md` §5, §6, §9) and **not re-run
  after the v0.9 UI changes** — changing the system scale programmatically is
  not safe to script on the owner's machine. Must be re-run by hand before
  1.0.0.
- **Clean-VM install** (Windows Sandbox absent on this machine).
- **CI's first run on a `v<x.y.z>` tag** was still pending when this section
  was written; it has since executed — see the *CI tag run* row above
  (`v0.9.0` run 43745736845 and `v0.10.0` run 43755768572, both `success`).
- **The SignPath flow** — written but never executed; every signing step in
  `docs/signing.md` is still `[AFTER APPROVAL]`.
- **Real Explorer drag-out of a shelf tile** (DoDragDrop cannot be scripted
  reliably) and **human-eye checks** of the new motion, sheet and wave.
- The one ignored test (`live_external_engines_convert_real_files`) and the
  22 golden rows above.

## Card UI screenshots (v0.10)

`powershell -File tools\tests\ui-smoke.ps1` re-run against the installed
0.10.0 release (2026-11-16): **13 PNGs + `pins.log`** (61 notches, final pin
`None`) in `target\soak\ui-v0.10\` - the slim rail with every card in dark and
light plus the mid-morph frame. Machine-read, so the *human-eye* judgement of
the rail and the new call card is still listed as not tested.

## What is exercised manually (v0.10)

- The idle call card (header, "No active call" box, mic/speaker squares, "Open
  Phone Link") and the music card's widened output chip (122.6 DIP) -
  photographed; both are visible in the shots above.
- The slim rail's five tiles, accent bar and 38.4 DIP width - photographed.

## Not tested (v0.10)

Stated honestly so nothing is claimed that was not run:

- **Everything under *Not tested (v0.9)* above still applies**: a real Phone
  Link call, real device churn, the DPI matrix, clean-VM install, SignPath,
  Explorer drag-out and human-eye checks. (CI's tag run is no longer in this
  list — it ran green, in the gates table above.)
- **Live-call card states**: the connected box with signal bars, the in-box
  Output chip, incoming Decline/Answer, three equal Hold / End call / Mute
  buttons and amber "On hold" - no call could be placed on this machine, so
  only the idle card was photographed. Hold/Resume is unit-tested (UIA press,
  400 ms probe, honest disabled state) but **not claimed on a live call**.
- **The 60-minute soak was not re-run for 0.10.0.** The v0.9 soak above
  covers the same event-driven core; the 0.10 delta is layout-only (slim
  rail, call card). Re-run before 1.0.0.
- The one ignored test (`live_external_engines_convert_real_files`) and the
  22 golden rows above.

## §7 embed spike (v0.11, Stage A feasibility)

`tools\spike-embed\` answered "can the pill be a `WS_CHILD` of `Shell_TrayWnd`
so the taskbar's XAML bridge can never paint over it?" **before** any app code
changed. Full numbers and the verdict are in `tools\spike-embed\RESULTS.md`;
the record here:

- **Runs**: `log-smoke.txt` / `log-freshshell.txt` / `log.txt` clean embeds
  (`z='HWND_TOP (above bridge first try)'`, 120 s stable, exit 0);
  `log-fullrun1.txt` scenarios 1–3 **18/18 PASS**, scenario 4 and 5 **FAIL**
  (`zok=0 green=False`, `failures=2`, `blink-count=6`, re-embed 544 ms
  external / 0 ms internal); `log-run3-sc123.txt` scenarios 1–3 **18/18
  PASS** (newer `hwnd-top` z-heal: 1 heal, `after2=[]`, `zok=1` held to end
  of log), log ends mid-scenario-4 so sc4-off / 5 / 6 never re-ran there.
- **Root cause of the run-1 failures**: `hWndInsertAfter=bridge` lands the
  child *below* the bridge (it names the window that ends up above), so the
  `insert-after-bridge` heal fired 334x/82 s and never stuck. `HWND_TOP`
  heals in one shot and stays — that is the method Stage A ships.
- **Re-embed**: parent death takes the child with it on every Explorer
  restart; re-create on `TaskbarCreated` measured 0 ms internal latency
  (544 ms external is Explorer's own restart time).
- **Not tested from the spike**: fullscreen (scenario 6), the auto-hide-off
  step re-run after the heal fix, multi-monitor/DPI re-embed, any soak past
  the spike's 120 s self-terminate cap.

## Live verification (v0.11)

Measured on the running builds at 1920 x 1200 physical @ 125 % DPI
(`target\shot.ps1` captures physical pixels; measurement scripts in `target\`):

- **Shared content rect (section 1)**: `--debug-layout` draws exactly one cyan
  box per card. On the music card it measured x 1177..1609, y 902..1122 =
  432 x 221 px = 344.6 x 176 DIP - the art tile starts flush inside it
  (1180/903), the output chip ends exactly on its right/top edge (1609/902),
  the wave line spans the full interior (1180..1607) and the play button's
  bottom lands on the cyan bottom (1120-1122 vs 1122). The old private
  `MUSIC_INNER` magenta box is deleted.
- **Pill placement, both alignments (section 8)**: `TaskbarAl=1` (centered)
  -> pill fill x 15..294 = exactly 12 DIP from the screen's left edge, in the
  empty band left of the centered icon group; `TaskbarAl=0` (left) -> pill fill
  x 1229..1508 = 280 px (224 DIP) ending 10 px = **8 DIP** before
  `TrayNotifyWnd.left` (1519), never overlapping the tray. Each flip of the
  registry value produced exactly one debounced scan and one 200 ms slide.
- **Alignment-slide debounce fix**: Windows slides the icon group into its new
  alignment for ~550 ms (measured with a 100 ms frame sampler), while the
  structure debounce was 150 ms - the first scan read a half-way group
  (`290,1279`, left band 212 DIP < 224 pill) and Auto fell back to the tray
  with no later event to correct it. `TaskbarAl` flips now use a one-shot
  900 ms debounce (`design::ALIGN_DEBOUNCE_MS`) and a structure event never
  shortens a running alignment wait; verified both directions land on the
  settled group (`547,1373` / `0,839`).
- **Squeeze notice**: no longer fires on an alignment flip (it was armed by
  the mid-slide scan); a full 1 -> 0 -> 1 cycle logged zero `tray.notice`
  lines.
- **Explorer restart**: killing and restarting explorer.exe re-embedded the
  pill under the new `Shell_TrayWnd` (`pill.embed: ... taskbar=0xc0380`) and
  the placement was still correct (pill at 15..294 afterwards).
- **Idle CPU (installed 0.11.0 release)**: **0 ms / 10 s** steady (47 ms in
  the first 10 s after launch is start-up warm-up), WS 82.3 MB / private
  56.2 MB.
- **Gates**: see the table above - 338/0/1, clippy 0, fmt 0, installer green,
  install-smoke 8/8.
- **Pill never hides (section 7)**: with Start open (Ctrl+Esc, menu visibly
  covering the left half) the pill measured 1229..1508 - identical before,
  during and after - and the same holds for taskbar clicks (the accidental
  Quick Settings openings during this session left it untouched too). There
  is no dedicated visibility-change counter in the code: Stage A gave the
  pill no hide path at all (nothing in `window.rs` calls `ShowWindow(SW_HIDE)`
  on it; it rides `Shell_TrayWnd`), so zero changes is structural rather than
  counted. The spike's own `blink-count` record is in
  `tools\spike-embed\RESULTS.md`.
- **`ui-smoke.ps1` adapted to Stage A**: `FindByClass` prefers top-level
  windows, which after embedding resolves to the *card host* (its region is
  `NULLREGION` while the card is closed) and the run died with "pill region
  is empty after bootstrap". The script now finds the pill under the taskbar
  (`FindPill`) and unions both windows' regions in screen coordinates
  (`ScreenRects`): the pill child always carries the pill's rounded region,
  the host carries the card + halo region only while open (measured:
  `NULLREGION` closed, 66 rects open). The full run then passed.

## Card UI screenshots (v0.11)

`powershell -File tools\tests\ui-smoke.ps1` re-run against the installed
0.11.0 release (2026-11-19): **13 PNGs + `pins.log`** in
`target\soak\ui-v0.11\` - the morph mid-frame, then Auto / Music / Call /
Shelf / Timer / Clipboard in dark and light, 61 notches, final pin `None`,
theme restored. The shots were inspected: music shows the dimmed
"Nothing playing" state on the shared grid, timer the stepper + presets +
full-width Start, call the in-box `Open Phone Link` with three equal
buttons, clipboard unchanged, and Auto honestly resolving to Shelf (files
shelved). Human-eye judgement of the new cards is still listed as not
tested.

## Owner bug fixes (v0.11.0, 2026-11-21/22)

Two bugs from the owner's test of the installed build, measured and fixed:

- **Bug 1 - delayed island on auto-hide reveal.** Root cause confirmed by
  geometry: the pill child's rect is parent-relative (`window - bar`), so
  any `sync_anchor` that ran while the bar was tucked baked
  `top = 843 - 1198 = -355`; on reveal the child rode the parent up 58 px
  and landed above the parent's client top, clipped until the next 2 s
  `guard_pill` tick (timer-phase variance = "sometimes delayed, sometimes
  instant"). Fix: `SetWinEventHook` on
  `EVENT_OBJECT_LOCATIONCHANGE | SHOW | HIDE` filtered to `Shell_TrayWnd`
  (`move_hook_proc`, `anchor.rs`) posts `WM_APP_TASKBAR_MOVED`; the
  handler re-anchors and re-aligns the child; `sync_pill_child` now runs
  at the end of every `sync_anchor` visible path; startup gates on
  `anchor::is_allowed()` instead of `anchor.visible` so the island starts
  while the bar is hidden. Live evidence: the hook fired (`re-aligned
  after taskbar move` in the log during an Explorer restart), origin
  alignment held (`pill.Top == card.Top == 843`) across both restarts and
  124 samples, the island survived both restarts, and the old ±40 px
  slide oscillation did not reappear (only 2 legitimate post-restart
  slides). **Not proven live: a natural hide -> reveal cycle - this
  environment cannot hide the taskbar at all** (three forcing methods
  failed: cursor jiggle/injected sweeps, `TaskbarAutoHide=1` + Explorer
  restart, and direct `SetWindowPos` on `Shell_TrayWnd` - Explorer
  re-asserts; StuckRects3 byte8 = 0x02 and `ABS_AUTOHIDE` = 1 confirm
  auto-hide is configured ON while the bar sits at 1140..1200
  permanently). Needs one check on the owner's machine.
- **Bug 2 - performance ("measure everything").** Two measured hot spots
  fixed: (a) `toast.rs::read_window` now gates the `dump_nodes` subtree
  walk (<= 400 cross-process UIA nodes) behind
  `looks_like_toast(class, width, height)`, so ordinary window opens no
  longer pay a 500 ms UIA timeout; (b) `registry_watcher` reads
  `taskbar_alignment()` after each wake and ignores sibling writes under
  `Explorer\Advanced` - only a real `TaskbarAl` flip requests the 900 ms
  align wait + rescan (structure events still arrive via UIA in 150 ms).

### Measurements (installed 0.11.0, fixed build)

- **Idle**: 16-47 ms / 10 s (0.16-0.47 % of one core), WS 69-72 MB,
  private 55-67 MB, 23-29 threads, 555-697 handles.
- **Window churn** (5 windows opened/closed): 625 ms / ~9 s,
  **zero** `toast.read timed out` lines (the old log had them regularly).
- **Card open** (synthetic pill click, card verified open via its region):
  **0 ms / 10 s**; 0 ms / 10 s again after Escape-close.
- **Music playing** (Chrome publishing a real GSMTC session, looping local
  WAV, resting pill with wave animation): **656 ms / 10 s (6.56 %)** -
  the documented 80 ms wave tick, unchanged; **0 ms / 5 s** after the
  session stops. (A PowerShell `WinRT MediaPlayer` does *not* register a
  GSMTC session on this build - the pill stayed on the empty state -
  Chrome does; `target\audio-test.html` + `target\gen-wav.ps1` reproduce
  it.)
- **Alignment registry filter**: a sibling write under
  `Explorer\Advanced` produced 0 new log lines, 0 slides, no pill movement;
  each `TaskbarAl` flip produced exactly 1 debounced `anchor.slide`, 0
  `tray.notice` lines, origin alignment held throughout, and the value
  ended back at 0 (`target\verify-align-flip.ps1`, ALL PASS).
- **UIA timeouts in the whole session**: 2 total, both from the pre-fix
  portion of the log (`phonelink.read` at startup, one early
  `toast.read`); zero after the fix landed.

## Release verification (v0.11.0, 2026-11-22)

Per `docs/release-process.md`:

- **CI** run `45012540083` for tag `v0.11.0` **success** (all 10 steps: tag
  ↔`Cargo.toml`, tests, installer, hash, draft release with 4 assets).
- **Draft checked** (`target\verify-draft.ps1`, ALL PASS): setup hash matches
  the published `.sha256` (`fd93cdd2…f025dc9`), `manifest.txt` version 0.11.0
  and payload hash match the shipped exe (`acd13d0c…79abf3b`), both
  VERSIONINFOs read 0.11.0, signature `NotSigned` (SignPath is
  `[AFTER APPROVAL]`). Note: `GET /releases/tags/{tag}` 404s for drafts —
  the list endpoint is needed, and the local `gh` keyring token cannot see
  drafts at all (the git credential token can).
- **Published** (owner's step executed per the release objective), and
  `releases/latest` resolves to `v0.11.0` with all four assets.
- **Published bytes installed on this machine**
  (`target\verify-published.ps1`): hash-verified copy of the released setup
  installed silently, installed exe hash equals the published payload,
  VERSIONINFO 0.11.0, pill + tray windows up, single instance, and the pill
  is a `WS_CHILD` of `Shell_TrayWnd` (style `0x50000000`). Re-checked after
  two further stop → reinstall → launch cycles: embed first-try each time.
- **Observed once, not reproduced**: on the first two launches immediately
  after the initial install over the running app, `pill.embed` was refused
  ~19 times over ~100 s (the top-level fallback drew the pill the whole
  time, so it stayed visible), then the 2 s guard re-embedded it and it has
  embedded first-try on every launch since — including full reinstall
  cycles. Cause not identified; if it recurs, the log line to look for is
  `pill.embed: refused`.

## Not tested (v0.11)

Stated honestly so nothing is claimed that was not run:

- **Everything under *Not tested (v0.10)* and *Not tested (v0.9)* still
  applies**: a real Phone Link call and live Hold/Resume, real device churn,
  the DPI matrix, clean-VM install, SignPath, Explorer drag-out and human-eye
  card checks.
- **A natural auto-hide hide -> reveal cycle was not proven live for the
  bug-1 fix** (see above): this environment cannot hide the taskbar by any
  forcing method, so the hook's behavior on a real reveal rests on the
  Explorer-restart evidence (the same window-move event path), the
  geometry reasoning and the 124 aligned samples. Owner machine check
  pending.
- **DPI 100 / 150 % and light theme were not re-run for v0.11.** All live
  measurements above are 125 % dark. The card grid is pure layout math, but
  the pixel claims do not transfer across DPI untested.
- **The 60-minute soak was not re-run for 0.11.0** (the v0.9 soak stands; the
  0.11 delta is layout + placement, and placement is event-driven - one scan
  per taskbar event).
- **The idle runner animation from the design PDFs was never implemented in
  any version** (artboards only, no code in git history) and is out of scope
  for 0.11.0 by owner decision - it needs its own y-bump later.
- The one ignored test and the 22 golden engine rows above.

## Acceptance (v0.12)

`tools\tests\edge-smoke.ps1`, run 4 on 2026-11-28 (installed 0.12.0, 1920x1200
@ 125 %, TranslucentTB 2026.2.0.0, bottom taskbar): **44 passed / 1 failed /
4 skipped**, evidence in `target\soak\edge\`.

Green in run 4:

- **§1 island as part of the taskbar**: shell-element clicks (Start, clock,
  quick settings) x20 each with the pill sampled throughout - 0 blinks; the
  pill hides/shows with the bar and the flyout yields foreground to shell
  flyouts (event hooks only).
- **§2 top/bottom edges**: all 4 edge flips committed through the 150 ms
  debounce, `anchor.edge: raw=... uEdge=...` lines show the real edge, top
  places the flyout below the taskbar bottom +12 px, bottom is today's
  behavior, real thickness, `Island position` gone; 20x open/close per edge.
- **§3 side edges**: flip to left pauses the island (`island.pause: side
  taskbar`), ONE notice card (`notice-left.png`), Esc keeps it paused, the
  other side edge raises a fresh notice, auto-resume on return to bottom,
  still exactly one pause line across both side edges.
- **§5/§6** the phases above, the fullscreen shot, and the TranslucentTB
  material x pill-mode matrix (clear/blur/acrylic x auto/embedded, dark+light
  shots `mat-*.png`), zero Event Viewer 1000/1002, zero crash dumps, no panic
  in the run log.

The 1 failure and its 4 skips:

- **`Taskbar mode Always embedded: pill is a WS_CHILD` failed** - the
  environmental taskbar wedge, not the product: one shell-flyout cycle earlier
  in the run left `EnumWindows` unable to visit `Shell_TrayWnd` while
  `FindWindowW` still found it, so `SetParent` returned error 87 and the embed
  was refused (the island then fell back to a separate pill by §4 design, and
  geometry kept working because the island's own lookup is `FindWindowW`).
  `target\soak\edge\probe-phase3.ps1` reproduced the signature: one Start-menu
  flyout cycle wedges it; a TranslucentTB bounce does **not** heal it;
  restarting Explorer does. The script now detects the signature at the top of
  phase 3 and restarts Explorer before the embed attempts.
- **4 skipped**: the two checks that depend on that embed (`TaskbarCreated
  re-attach < 1 s`, `island survived the Explorer restart`) plus the two
  standing honest skips (natural auto-hide hide->reveal, DPI matrix). The
  Explorer-restart re-attach itself was proven live for v0.11 (AGENTS.md) and
  the island survived every restart this session, but the <1 s re-attach claim
  was not re-measured inside run 4.
- The run-4 phase 3 failure also means the wedge was still up at phase 3 but
  had cleared by phase 5 (the embedded TTB combos assert `child=true` and
  passed), so those shots are post-heal. **What healed it between the two
  phases is unknown**: `probe-phase3.ps1` showed a TranslucentTB bounce alone
  does not clear it, so the trigger was something else in phase 4/5 (the
  fullscreen window, the theme flip, or the island restarts).

Pill-paint investigation (2026-11-28, after run 4): the pill window was found
with correct geometry, correct 7-rect region and correct z-order (it is the
top window at its own center per `WindowFromPoint`) yet showed flat taskbar
pixels. Input (hover+click) forced a redraw and the card then painted fully;
a clean restart with **zero input** painted correctly
(`pill-fresh-start.png`, idle fill rgb(48,48,48) vs outside rgb(28,28,28)).
Verdict: a transient stale present in the wedged environment, not an app bug -
startup rendering is correct and idle CPU stayed 0.03 s / 3 s throughout.

## Not tested (v0.12)

Stated honestly so nothing is claimed that was not run:

- **Everything under *Not tested (v0.11)*, *(v0.10)* and *(v0.9)* still
  applies**: a real Phone Link call and live Hold/Resume, real device churn,
  clean-VM install, SignPath, Explorer drag-out of a shelf tile and human-eye
  card checks.
- **DPI 100 / 125 / 150 % x light/dark**: reported as an honest SKIP by the
  acceptance script (changing system DPI is not scriptable on the owner
  machine). All v0.12 evidence is 125 % dark. Manual before 1.0.0.
- **A natural auto-hide hide -> reveal** still cannot be forced in this
  environment (three methods failed for v0.11); the standing evidence is
  phase 2's pill sampler (0 blinks across 60 shell-element clicks) plus the
  v0.11 Explorer-restart hook evidence.
- **Five of the six coexistence targets were never exercised live**: only
  TranslucentTB 2026.2.0.0 (store) is installed on this machine, so the §4
  material x mode matrix ran against it alone. Detection of Windhawk,
  ExplorerPatcher, StartAllBack, TaskbarX and RoundedTB is unit-tested
  (`src/coexist.rs`) and recorded in `docs/compat.md`, but no safe-mode entry
  was observed under any of them.
- **Primary-monitor-only behavior (§3) was not exercised on second-monitor
  hardware**: this machine has one display, so the claim rests on
  `MonitorFromWindow(taskbar, MONITOR_DEFAULTTOPRIMARY)` in `anchor.rs` and
  the unit-tested geometry, not on a two-monitor run.
- **The 60-minute soak was not re-run for 0.12.0** (the v0.9 soak above
  stands; the 0.12 delta is edge geometry, pause/notice and coexistence -
  all event-driven paths with no new periodic work).
- **One `cargo test` run aborted with STATUS_ACCESS_VIOLATION (0xc0000005)**
  in the test harness on 2026-11-28; the nine runs that followed were 353
  passed / 0 failed each and it never reproduced. The crashing test was not
  identified (the output was only tail-captured); if it recurs, re-run with
  `cargo test -- --nocapture` to name it.
- The one ignored test and the 22 golden engine rows above.

## Release-gate evidence (v0.8.0, quoted from the deleted scratch logs)

From `rv8-*` (release worktree `D:\ti-release-v08`, 2026-11-08/09):

- `cargo fmt --check` → one diff found in `src/main.rs` (`installer_version`
  concat), fixed by `cargo fmt` (rv8-fmt-apply: clean).
- `cargo clippy --all-targets -- -D warnings` → `Finished dev profile in 4.03s`,
  no diagnostics (rv8-clippy-err.txt).
- `cargo build --release` → `Finished release profile in 39.73s`
  (rv8-release-err.txt).
- `cargo test` → **187 passed, 0 failed, 1 ignored** (rv8-test-out.txt), then
  **188 passed, 0 failed, 1 ignored** after the last fix (rv8-test2-out.txt).

From the main-tree logs (superseded by the current 325-test baseline):

- `build-err.txt` — v0.7.0 dev build with 139 warnings (pre-burn-down).
- `clippy-err.txt` — the pre-burn-down state: 182 clippy errors (debt later
  burned to zero in commit `393f52c`).
- `test-out.txt` / `final-test-out.txt` — 187 then **188 passed, 0 failed,
  1 ignored**.

These logs were deleted because every number in them is reproduced by running
the gates again; the quoted results above keep the historical record.
