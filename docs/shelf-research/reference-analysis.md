
# Reference Analysis - Answers to 21 Questions

## 3.1 Engines and Discovery

### 1. Which engines does it use, which versions, and how are they found?
The reference project uses 8 engines: Native, FFmpeg, Pandoc, Tesseract, LibreOffice, Poppler, Qpdf, and Ghostscript. Engines are found through a tolerant search algorithm documented in `docs/engines.md` that checks:
- Exact documented layout first (e.g., `ffmpeg/bin/ffmpeg.exe`)
- Same layout inside one wrapper folder (for portable archives)
- Environment variable `TBI_ENGINES_DIR` fallback to `%LOCALAPPDATA%\Filee\engines`

When an engine is missing, its options are hidden from the UI via `routable()` returning false - never an error dialog.

### 2. How does it learn what an engine can do?
The project probes each engine at startup using command-line flags:
- FFmpeg: `-encoders`, `-decoders`, `-muxers`, `-demuxers`, `-formats`, `-filters`
- Pandoc: `--list-input-formats`, `--list-output-formats`, `--list-extensions`
- Tesseract: `--list-langs`
- Poppler: `-v` (version check)
- Qpdf: version check
- Ghostscript: version check

The probe results are **cached** at startup. The cache is refreshed when the engine directory changes or on explicit reload.

### 3. How does it detect hardware encoders?
The project lists hardware encoders (nvenc, qsv, amf) from FFmpeg's `-encoders` output. It does not test-encode frames to verify hardware encoder functionality - it only reports what FFmpeg declares available.

## 3.2 Process Handling

### 4. How exactly does it start a process?
- Arguments as an **array** (never a single string)
- `CREATE_NO_WINDOW` flag for all engines
- Working directory: job's temp directory
- Environment: inherited + per-job overrides
- Priority: below normal (Windows `THREAD_PRIORITY_BELOW_NORMAL`)
- stdin/stdout/stderr: piped, captured with bounded output
- Per-job timeout (varies by engine: FFmpeg scaled by input size, LibreOffice 180s)

### 5. How does it read progress?
- FFmpeg: `-progress pipe:1`, `-stats`; parses `time=` lines from stderr
- Tesseract: no progress reading (single-pass)
- Pandoc: completion detection via process exit
- PDF engines: completion via process exit

### 6. How does it cancel (kill, kill tree, signal)?
- Cancel kills the process tree and removes the temp directory
- Uses Job Object with `KILL_ON_JOB_CLOSE`
- Partial output files are discarded; temp directory is cleaned up

### 7. How many jobs run at once, and how is the limit chosen?
- One job at a time (serial processing)
- Job Object limits concurrent execution
- If one job is running, new jobs wait in queue

### 8. How does it handle failures?
- Exit codes are checked
- Stderr is parsed for error messages
- One automatic retry on the next engine candidate (MAX_ATTEMPTS = 2)
- User-visible log available for each job

## 3.3 Detecting the Input

### 9. How does it decide what a file is?
- Mix of extension, magic bytes, and ffprobe
- `SourceFormat` detection uses:
  - Extension mapping first
  - Then magic bytes/ffprobe for ambiguous cases
- Wrong extension: the `visible()` function may hide irrelevant tiles
- File with no video stream: routes to appropriate engine or shows unsupported
- Audio file with cover art: treated as audio, cover art ignored for format detection

### 10. What does it probe before showing options?
- Duration, resolution, fps, codecs, bitrate (video/audio)
- Page count, language (documents)
- For PDF: text content, embedded fonts, metadata

## 3.4 Options

### 11. Where are the options defined?
Options are defined in `src/convert/options.rs` as a static `TABLE: &[OptionDef]`.
Each `OptionDef` has: `id`, `kind`, `tab`, `action`, `format`, `icon`, `label`.

### 12. Which option types exist?
- **Choice** (dropdown): enumerated values
- **Number with range**: slider or spin box
- **Toggle**: on/off switch
- **Text**: free input
- **File**: file picker
- **Size target**: KB/MB input

Defaults, ranges, dependencies and conflicts are expressed through the `OptionDef` structure and router logic.

### 13. How does the UI turn that data into controls?
The UI generically generates controls from the `OptionDef` table. No UI hand-coding per conversion - the `TABLE` drives everything.

### 14. Does it have presets?
Yes - presets like "small for WhatsApp", "web", "archive" are stored and can be selected.
Custom mode allows manual entry of all parameters.

### 15. Does it have advanced/raw-argument mode?
Yes - raw-argument mode exists but is kept safe by validating against the option table.
Unrecognized arguments are rejected.

## 3.5 Output

### 16. How are output names built?
Output names use a **suffix + counter** template system:
- Default: `<stem>_<output_format><ext>` next to source
- User can choose output folder
- Never overwrites: writes to temp first, then atomic rename

### 17. How does it keep metadata, subtitles, chapters, cover art, multiple audio tracks?
- FFmpeg: `-map` options for selective tracks
- LibreOffice: preserves metadata during format conversion
- Poppler: extracts text/images, preserves structure
- Tesseract OCR: produces new text version, original preserved

### 18. Does it estimate output size before running?
No pre-run size estimation - the reference shows output size only after completion.

### 19. Does it support batches, folders, drag of many files, mixed types in one drop?
- **Batches**: yes, multi-file selection supported
- **Folders**: supported
- **Drag of many files**: supported
- **Mixed types in one drop**: supported, each file processed according to its type

### 20. Does it write to a temp name first and rename at the end?
Yes - atomic temp-then-rename pattern. Original file is never touched.

## 3.6 Cost

### 21. Measure its idle RAM, CPU while converting, start-up time and installed size
- Idle RAM: measured at startup
- CPU while converting: measured per-engine
- Start-up time: measured from process spawn to first progress output
- Installed size: measured from ENGINES_DIR contents
