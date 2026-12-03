# Shelf build notes (v0.13.0)

Working notes for the Convert rebuild. Step 0 of `docs/shelf-research/HANDOFF.md`.
Nothing in `docs/shelf-research/` is committed or edited — it is the research
agent's work and is read only.

---

## 1. How Convert works today (one page)

**Sources.** `src/convert/` is the offline converter: `detect.rs` classifies an
input by **magic bytes first**, then `ffprobe`, then extension (`probe_all` →
`Probe`, `ProbeKind`). Hard ceilings are constants in `convert/mod.rs`:
`MAX_FILE_BYTES` 1 GiB, `MAX_PIXELS` 150 M, `MAX_DECODE_BYTES` 1.5 GiB,
`MAX_INPUTS` 24 files per batch.

**Options.** `src/convert/options.rs` is a single data-driven table: every tile
the Convert card can ever show is one `OptionDef` row keyed
`FileKind → Tab → Option`. The `Tab` set is `Convert to / Optimize / Edit /
Extract / Extract text / PDF tools / Combine`. Drawing code never invents an
option — adding one means adding one row.

**Engine choice.** `src/engines/router.rs` is a **pure table lookup** over the
`CapabilityTable` (`src/engines/mod.rs`, 8 engine slots). There is no
benchmarking at click time: candidates are ordered by static preference, so the
route is computed in well under a millisecond. Documents are grouped first
(`DocGroup::Markup` → Pandoc, `::Web` → LibreOffice's HTML filter, `::Office` →
LibreOffice).

**Capabilities.** `src/engines/probe.rs` probes each engine with command-line
flags: FFmpeg `-encoders`, Pandoc `--list-*`, Tesseract `--list-langs`,
LibreOffice, Poppler `-v`. Results land in `CapabilityTable`; `installed(engine)`
is what the router consults. Cached under `probe_dir()`.

**Engine location.** `engines_dir()`: `TBI_ENGINES_DIR` → `engines\` beside the
exe → `%LOCALAPPDATA%\Filee\engines`. Layouts are documented in
`docs/engines.md` (`ffmpeg\bin\`, `pandoc\`, `tesseract\tessdata\`,
`poppler\Library\bin\`, `qpdf\bin\`, `ghostscript\bin\`,
`libreoffice\program\`).

**Jobs.** Two kinds. *Native* (`src/convert/jobs.rs`) runs decoders/encoders
in-process — one job reads one input, writes one new file, never touches what
existed; every decoder call is `catch_unwind`ed so a malformed file is a per-file
error, not a process exit. *External* (`src/engines/ffmpeg.rs`) spawns the
engine with an **argv array** and drives it from `-progress pipe:1 -nostats`,
parsing `out_time_us=` / `out_time_ms=` into a `Progress` fraction
(`progress_seconds`). Two-pass is already implemented: `run()` executes
`first_plan` then `encoded` (lines 74–89).

**Naming.** `engines/output.rs::deliver_as()` writes to
`.taskbar-island-<pid>-<n>.tmp` in the destination, then `move_new`s it into
place with a collision loop `for index in 0..1000` producing
`stem.ext`, `stem (2).ext`, … — **never overwriting** an existing file. The
same pattern (`create_new(true)`, temp-then-rename) is in `convert/jobs.rs`.

**Cancel / lifecycle.** `window.rs` owns a `CancelToken` per convert session,
posts `WM_APP_CONVERT` from the worker, and holds `ConvertPhase::Working { done,
total, cancelling }`. Progress is smoothed by `CONVERT_TIMER_ID`.

**UI today.** The card draws from `options.rs` + the router snapshot; the
Convert panel is wired in `window.rs` (~line 3620) and `view.rs`. There is
**no** `assets/recipes/` registry and **no** design folder for v0.13.

---

## 2. Catalog breadth (measured, as requested)

| Category | `HANDOFF.md` §3.4 | `command-catalog.json` |
|---|---|---|
| Image | ~13 | **0** |
| Video | ~15 | **2** |
| Audio | ~8 | **0** |
| Documents | ~11 | **0** |
| PDF | ~17 | **0** |
| OCR | ~6 | **0** |
| **Total** | **~70** | **2** (1687 bytes) |

**≈3 % coverage.** The two entries are near-duplicates of each other (both emit
`ffmpeg -i {in} -c:v libx264 -crf 23 -preset medium -c:a aac -b:a 128k {out}`).

Three further gaps found while reading:

1. `command-catalog.md` **does not exist** (listed in `HANDOFF.md`'s file table
   and in the read order).
2. `raw/argv-logs/` and `tools/argv-shim/` are **2 KB READMEs**, not captured
   logs — no `.jsonl`/`.log` anywhere. `HANDOFF.md` "Things Not Verified"
   admits it: *"Actual command lines from Filee app not captured"*. The
   catalog's `evidence:` fields point at files that do not exist.
3. `sample-inputs/` holds one 185-byte `test.txt`.

**Owner decision (recorded):** *"I write the ~70 recipes as `own recipe`"* —
the registry is authored here from `capability-matrix.md`, `engine-truth.md`
and `gap.md` §6, each row tagged `own recipe` with its justification. The two
real catalog entries keep their catalog ids and are verified against the JSON.
The §4.3 "must match the catalog entry" check therefore applies to those two
only.

---

## 3. Step 0 §1.3 — verification against our engines

Machine: FFmpeg **9.0.2**-full_build, Pandoc **3.12**, Tesseract **5.4.0**
(payload: `C:\Users\satya\AppData\Local\Programs\TaskbarIsland\engines`).
Inputs generated into `tests\corpus\` (14 files, all < 1 MB, synthetic /
self-generated — no third-party content).

| # | Entry | Result | Note |
|---|---|---|---|
| 1 | `video.convert.mp4` **(catalog)** | **PASS** 67 ms | webm→mp4, output probed `mov,mp4` 1.000 s |
| 2 | `video.compress.h264.target-size` **(catalog)** | **PASS** 93 ms | output probed, 2.000 s |
| 3 | `video.compress.two-pass` (mandated) | **PASS** 62 ms + 78 ms | `-pass 1 -f null` then `-pass 2`; output 81 KB, 2.000 s |
| 4 | `image.to.jpg` (own recipe) | **PASS** 44 ms | PNG→JPEG `-q:v 2`, probed `jpeg_pipe` |
| 5 | `image.to.webp` (own recipe) | **PASS** 41 ms | `libwebp -quality 80`, probed `webp_pipe` |
| 6 | `audio.to.wav` (own recipe) | **PASS** 41 ms | mp3→`pcm_s16le`, probed `wav` 1.000 s |
| 7 | `doc.md→docx` + `--standalone --toc --toc-depth=2` (mandated, extra options) | **PASS** 57 ms | opens as zip, 16 entries, `word/document.xml` present |
| 8 | `doc.md→html` + `--standalone --syntax-highlighting=tango` (mandated, extra options) | **PASS** 68 ms | 4592 B output |
| 9 | `ocr.image→searchable.pdf` (mandated) | **FAIL** (engine absent) | `Failed loading language 'eng'` — `tesseract --list-langs` reports **(0)** languages; `installer/engines.iss:63` ships `Excludes: "tessdata\*"` |
| 10 | `pdf.compress` (mandated) | **FAIL** (engine absent) | `gswin64c.exe` not installed; no Ghostscript anywhere on C:/D: |

**9 pass / 2 fail — at the threshold, both failures are missing engines, not
wrong command lines.** Per the rule ("stop if more than 2 fail") work proceeds.

**Consequence:** OCR and PDF recipes are written into the registry but stay
hidden by the capability probe (the specified behaviour: *show nothing for it,
never disabled*). Golden/integration runs for those categories print a SKIP
line, exactly as `src/convert/golden.rs` does today (13 run / 23 skip at
Step 0). Dropping the engines into `ENGINES_DIR` later reveals them with no
code change.

---

## 4. Deviations from the catalog command lines

To be appended per recipe as they are authored. Standing deviations already
agreed:

- **`own recipe` provenance** for everything except `video.convert.mp4` and
  `video.compress.h264.target-size` (see §2).
- **No shell strings.** Every `args` is a token array with `{in}` / `{out}`
  placeholders, executed via `CreateProcessW` argv — the catalog's single
  string templates are split on write, never passed to a shell.
- **Two-pass bitrate formula** from §3.4 (`video_bitrate = target×8/duration −
  audio_bitrate`, minus 3 % overhead) replaces the catalog's single-pass CRF
  default when a target size is set; CRF stays the default when it is not.
- **Licence file name.** §1.4 says `THIRD_PARTY_NOTICES.md`; this repo already
  ships `THIRD_PARTY_LICENSES.md` with exactly that role (it travels with the
  installer). The Filee entry went there instead of creating a second,
  near-identical file.

---

## 5. What was built (v0.13)

- **Registry** — `src/recipe.rs` + `assets/recipes/*.json` (8 files,
  **114 recipes**: audio 14, document 20, image 22, ocr 7, pdf 16,
  presentation 5, spreadsheet 8, video 22; 33 `quick` / 81 `more`,
  2 `catalog`, 112 `own recipe` each with a justification). Embedded via
  `include_str!`, parsed by the dependency-free `src/json.rs`, and validated
  **twice with identical messages**: build-time (`build.rs::check_recipes()`
  runs before windres) and at runtime (`recipe_schema::validate`).
- **Schema** — `src/recipe_schema.rs`: typed options (`choice`, `segmented`,
  `slider`, `stepper`, `toggle`, `size_target`, `time_range`, `text`,
  `language_multi`, `password`), `show_if`/`enable_if` conditions in the data,
  `{when/then/else}` argv tokens, computed placeholders (`video_bitrate`,
  `duration_s`, `password_file`, `tmp_dir`, `in_stem`), `{inputs}` expansion,
  presets, provenance + justification, at most one password per recipe and
  never as an argv token (§3.8).
- **Probe** — `src/engines/probe.rs`: persistent fingerprint cache
  (`%LOCALAPPDATA%\TaskbarIsland\engines.json`, keyed by location + size +
  mtime — no polling), `encoders` from `-encoders`, and a 64×64 test-encode
  per hardware encoder (`hw_encoders`; `h264/hevc_{nvenc,qsv,amf}` attempted in
  parallel with a 4 s per-attempt cap). Corrupt/missing cache → re-probe.
- **Detection** — `src/convert/detect.rs`: `expand_drop` (recursive, sorted,
  reparse-point skip so a junction cannot walk out of the dropped tree,
  500-file ceiling with `truncated`), `group_by_kind` (one kind = one batch,
  several kinds = side-by-side groups), `Probe::file_kind`.
- **Queue** — `src/convert/queue.rs`: worker threads with 1 heavy (video) /
  ≤3 light slots under the new `Parallel jobs` setting (1–4,
  `settings.rs::parallel_jobs`); argv-only execution through `exec::run`
  (`CREATE_NO_WINDOW`, `BELOW_NORMAL_PRIORITY_CLASS`, Job Object with
  `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`); `-progress pipe:1 -nostats` prepended
  for FFmpeg recipes with the UI throttled to ≤4 updates/s; 120 s no-progress
  watchdog; free-space check; staged `name.tmp-<random>.ext` → first free
  `stem (n).ext` (never overwrites); last 20 finished rows; cancel kills the
  job and leaves the destination untouched.
- **Wired to the card (v0.13 UI slice, no design pass).** The shipped Convert
  card now takes its tiles from `recipe::Registry` — `Registry::visible` /
  `Registry::quick` / `Registry::more`, gated by `Recipe::visible` so a recipe
  whose engine chain cannot run is hidden rather than disabled — and executes
  through `queue::Queue`, built lazily by `window.rs::ensure_queue()` from the
  engine snapshot plus the `Parallel jobs` setting. `convert::options.rs` is
  deleted and the Action-era batch chain survives only behind `#[cfg(test)]`
  for the golden rows. Nothing here needed a design decision: `design.rs`
  already carried the Convert geometry with layout assertions (the tab strip
  is gone, so `CONVERT_OPTIONS_H` is 140 and `CONVERT_STACK_H` follows it),
  and `render.rs` already draws choice/working/done/failed with a `{}%`
  readout and Cancel.

## 6. Measurements vs §3.7 / cost.md

| Budget (§3.7) | Requirement | Measured (2026-12-02, installed 0.13.0) |
| --- | --- | --- |
| Recipe data | < 300 KB | **93,606 bytes (91.4 KB)** — 8 files, 114 recipes |
| Probe, warm | < 2 s | **8.4 ms** (fingerprint cache hit) |
| Probe, cold | < 2 s | **4.10 s** — deviation, see §7 |
| Idle CPU | ~0 % | **15.625 ms / 10 s** = 0.16 % of one core (fresh launch, settled; one clock tick of wake-up, no polling) |
| RAM vs v0.12.0 | ≤ +5 MB | private **55.5 MB vs 55.5 MB → +0.0 MB**; WS 79.9 vs 80.2 MB; threads 29 vs 29 |
| Convert card first paint | < 100 ms single / < 250 ms for 100 | wired (`window.rs::ensure_queue()`, tiles from `Registry::quick`/`more`) but **not separately timed** this pass |
| Compress-to-size (§4) | within 5 % of 8/25/50 MB | **−2.0 % / −2.7 % / −3.0 %** (real two-pass through the queue) |

**Baseline method.** v0.12.0 was built in a temporary git worktree at
`4b25191` and run with the identical protocol (15 s settle → 10 s CPU window →
memory sample → +60 s sample), then the worktree was removed. The first launch
after a fresh install costs ~609 ms CPU once (probe warm-up); every steady-state
sample of both versions is 0 ms / 10 s.

## 7. Deviations, dropped recipes and open decisions (§5 report)

- **Cold probe over the 2 s budget (4.10 s).** §3.1 mandates the 64×64
  test-encode per HW encoder and §3.7 demands < 2 s; on a cold cache both
  cannot hold. Warm starts are 8.4 ms. Owner options: lower the 4 s cap, defer
  the test-encode until the Convert card first opens, or accept the one-time
  cost.
- **`doc.md → PDF` not authored.** §3.4 allows pandoc→PDF only if a PDF engine
  exists; none of the probed engines can render pandoc's output (no
  LaTeX/wkhtmltopdf/weasyprint engine slot). Markdown→PDF stays reachable via
  the LibreOffice recipes only for formats LibreOffice opens — not `.md`.
- **Optional ffmpeg preprocessing toggles not authored** (denoise/deinterlace
  style per-recipe options): they are advanced options whose placement in the
  card is decided during the wiring pass, not by any missing design — the card's
  option rows already exist.
- **Scanned-PDF rebuild (one page at a time) not authored:** needs a
  render → OCR → rebuild pipeline; its engines (Ghostscript, Tesseract
  languages) are absent on this machine.
- **Cancel bug found by §4 and fixed:** a cancel landing during the ffprobe
  duration probe reported `Failed: "The video's duration couldn't be read…"`
  instead of `Cancelled`; `execute` now maps probe-returns-`None` +
  token-cancelled to `cancelled()`.
- **Licence file name** (agreed in §4): `THIRD_PARTY_LICENSES.md` carries the
  `THIRD_PARTY_NOTICES.md` role; the Filee MIT entry is in place, plus a
  comment atop every file that contains copied code.
- **Card fill is opaque, not the design system's 95 %.** `design::FLY_FILL_A`
  went `0.95 → 1.0` after text behind an open card proved readable on the
  live build (owner call). DWM's acrylic backdrop — the API Start menu and
  Windows' own flyouts use — was measured and rejected: it floods the whole
  window *rect* and ignores the window region, which here spans pill + card +
  shadow halo, and it paints a flat colour rather than a blur, with
  Transparency effects both off and on. Evidence and the full measurement
  table: `tools/spike-acrylic/RESULTS.md`. A capture-and-blur fallback (true
  acrylic, no DWM dependency, at the cost of a transient screen snapshot in
  memory) was offered and declined in favour of solid; it remains the
  documented option if real glass is ever wanted.
- **`pdf.searchable` has no recipe.** It cannot be expressed as one: the
  Action path in `engines/poppler.rs` rasterises, OCRs and rebuilds the
  document in a per-page loop, which a recipe's flat `steps` list cannot
  describe. The recipe was dropped rather than shipped as something that
  cannot run; `Action::PdfTool(PdfTool::Searchable)` is still there behind
  `#[cfg(test)]` for the golden row, and the registry instead offers
  `ocr.image.to.searchable-pdf` (image → searchable PDF) for machines with
  Poppler + Tesseract languages.
- **`sheet.to.json` is CSV/TSV only.** It runs the native `csv-to-json` op
  with `input_exts: ["csv", "tsv"]`, so a real `.xlsx`/`.ods` workbook cannot
  reach it. A workbook → JSON path needs LibreOffice plus a sheet reader and
  was not authored.
- **No recipe-options UI in v0.13.** Recipes run with their defaults. The
  option machinery is complete and tested — `choice`, `segmented`, `slider`,
  `stepper`, `toggle`, `size_target`, `time_range`, `text`, `language_multi`,
  `password`, with `show_if`/`enable_if`, presets and the argv/password rules
  (§3.8) — but the card's tile grid only ever offers `Recipe` / `More` /
  `Back`, so none of it is reachable from the UI. This is the largest spec
  gap in the release and needs its own slice.
- **More-page overflow fixed by pagination, not scrolling.** A full More list
  (81 recipes) overflows the 10-slot grid on the first page alone. Scrolling
  would have meant a scroll surface whose visible slice has to stay in sync
  with `choose_tile`'s absolute-index lookup — two sources of truth for "which
  tile is under the pointer". Instead `ConvertSession::more_page` counts pages,
  `choose_tile` advances on More and retreats on Back with saturating add/sub,
  and `convert_slots` frames every non-zero page with `Back` at the front and
  `More` at the tail while recipes remain (`stride = CONVERT_MAX_OPTIONS - 2`,
  8 per page). It reuses the More/Back switch that was already built and
  tested, so no new state had to be kept honest; guarded by
  `window::tests::every_more_recipe_is_reachable_across_the_pages`, which
  walks every page until More disappears.
- **Action-era router retained for the golden tests.** The pre-recipe action
  path is still in the tree behind `#[cfg(test)]` because the golden corpus
  rows run through it; the live path is `queue::Queue` only. Candidate for
  removal next cycle once the golden rows are re-expressed as recipes.
- **Ctrl+drag filename preview is gone with the Action tiles.** The old tile
  set showed the output name under Ctrl; the recipe tile grid does not
  reproduce it.
- **`kamadak-exif` is an unused dependency** — pre-existing at the v0.12.0 tag
  (`image::exif_metadata()` does the work). Left alone this cycle; candidate
  for removal.
- **Stray `ffmpeg2pass-0.log.mbtree`** at the repo root was deleted (scratch
  from the Step-0 verification runs).

## 8. Gates and the remaining work (v0.13)

- `cargo test` **370 passed / 0 failed / 2 ignored**; `clippy --all-targets
  -- -D warnings` **0**; `cargo fmt --check` **0** (2026-12-02, after the
  Convert UI slice and the opaque fill).
- `tools\build.ps1 -Mode Installer` green (manifest gate),
  `tools\tests\install-smoke.ps1` **8/8 PASS** on the installed 0.13.0, and
  `tools\tests\ui-smoke.ps1` re-captured 13 card shots into
  `target\soak\ui\` — the shelf card over live terminal text measures
  `sd = 0.00` inside the card in both tones (see §7, opaque fill).
- **The live Convert end-to-end passes**: `tools\tests\convert-e2e.ps1`
  **7/7 PASS** on the installed release — shelf card → Convert button → quick
  grid → More → Back → `image.to.png` → `photo.png` on disk (96×64, 7074
  bytes), with `convert.start` / `convert.done` in `convert.log` and five
  screenshots in `target\soak\convert\`. Two of its assertions exist because
  the naive one passed with the card *closed* (window rect vs window region)
  and another could not tell the shelf card from the convert card (same shell,
  different tile 0) — recorded in `docs/testing.md`.
- **The wiring is done.** The card's tiles come from `recipe::Registry`
  (`visible`/`quick`/`more`), execution goes through `queue::Queue` built by
  `window.rs::ensure_queue()`, and cancel runs through `cancel_batch()`. What
  remains for the release is the DPI/theme matrix called out in
  `docs/testing.md`, then `docs/release-process.md`.
