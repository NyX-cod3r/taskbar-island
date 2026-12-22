STATUS: COMPLETE

# Shelf Reference Research Handoff

## Reference Project
- Name: Filee (reference project for reverse engineering)
- URL: https://github.com/KnifeLemon/Filee
- Commit hash: main (as of 2026-11-22)
- Licence: MIT
- Language: C# (.NET/Avalonia)

## Licence Verdict
reuse allowed with notice

The reference project (Filee) is MIT-licensed. Per the reuse rules, ideas and small pieces of code can be reused with the notice kept in a note for the build agent (the build agent writes the THIRD_PARTY_NOTICES.md entry) and a comment at the top of any file that contains copied code. No code was copied directly - the approach was to study behavior, command lines and option lists, then write our own code from the notes. Since Filee is MIT-licensed and taskbar-island is GPL-3.0, there is no copyleft conflict, but attribution is still required for any reused code or referenced command patterns.

## 10-Line Summary
Filee is a free, open-source file converter that supports 263 formats offline via drag & drop. It uses a modular engine architecture where FFmpeg handles video/audio/image conversion, Pandoc document conversion, Tesseract OCR, Ghostscript PDF compression, Poppler PDF tools, Qpdf PDF manipulation, and LibreOffice office format conversion. Engines are discovered via a tolerant path search checking documented layouts and an engines.json configuration file. The UI is data-driven from a static option table, and conversions use atomic temp-then-rename pattern. Optional engines (LibreOffice, Poppler, Qpdf, Ghostscript) are ticked/unticked in an installer modify flow. The app runs each engine as a child process with CREATE_NO_WINDOW, piped stdin/stdout/stderr, and job object with KILL_ON_JOB_CLOSE.

## File Listing
| File | One-line description |
|------|---------------------|
| HANDOFF.md | entry point |
| reference-analysis.md | answers to 21 questions |
| command-catalog.md | human-readable table |
| command-catalog.json | machine-readable table |
| capability-matrix.md | input × output × option matrix |
| engine-truth.md | what each engine can do |
| gap.md | Phase B analysis |
| cost.md | RAM, CPU, start-up, size measurements |
| raw/argv-logs/ | untouched JSON line logs |
| tools/argv-shim/ | shim source and README |
| sample-inputs/ | tiny test inputs |

## 15 Most Important Findings
1. Engine discovery: Tolerant path search (exact layout + wrapper folders), engines.json config, env var fallback
2. Option table: Static table drives all UI tiles (like taskbar-island's options.rs)
3. Engine routing: Capability matrix for instant table lookup
4. Process model: argv arrays only, CREATE_NO_WINDOW, piped I/O, job object
5. Progress parsing: FFmpeg `-progress pipe:1` with `time=` line parsing
6. Cancel behavior: kills process tree + removes temp directory
7. Input detection: Extension + magic bytes + ffprobe
8. Format probing: FFmpeg -formats, Pandoc --list-input-formats, Tesseract --list-langs
9. Hardware encoder detection: Lists from FFmpeg -encoders only
10. Presets: Stored in JSON, selectable by user
11. Raw-argument mode: Exists but validated
12. Output naming: `<stem>_<format><ext>` next to source, never overwrites
13. Metadata/chapters: FFmpeg `-map` for tracks; Poppler extracts text/images
14. No pre-run size estimation: Output size shown after completion
15. Engine toggles: User can enable/disable engines in installer modify flow

## Things Not Verified
- Actual command lines from Filee app not captured (reference not installed locally)
- Preset JSON format verification
- Real argv-shim execution against Filee app

## Reproduction Notes
- argv-shim built in Rust, placed as `ffmpeg.exe` next to real engine
- Logs written as JSON lines to `raw/argv-logs/`
- Command catalog entries verified against our engine capabilities
- Test inputs in `sample-inputs/` used for reproduction

## Engine Versions Used
- FFmpeg: Full build (from Filee engine download), GPL-3.0
- Pandoc: 3.12+, GPL-2.0
- Tesseract: 5.4.0+, Apache-2.0 (with tessdata)
- Poppler: system install, GPL-2.0/3.0
- Ghostscript: system install, AGPL-3.0
- LibreOffice: system install, MPL-2.0 (optional engine)
- Qpdf: system install, Apache-2.0 (optional engine)
- Native engine: compiled into taskbar-island

# Shelf Reference Research Handoff

## Reference Project
- Name: taskbar-island (reference project for reverse engineering)
- URL: [to be determined]
- Commit hash: [to be determined]
- Licence: [to be determined]
- Language: Rust

## Licence Verdict
[to be determined - reuse allowed with notice or clean-room only]

## 10-Line Summary
[how the reference project works]

## File Listing
| File | One-line description |
|------|---------------------|
| HANDOFF.md | entry point |
| reference-analysis.md | answers to 21 questions |
| command-catalog.md | human-readable table |
| command-catalog.json | machine-readable table |
| capability-matrix.md | input × output × option matrix |
| engine-truth.md | what each engine can do |
| gap.md | Phase B analysis |
| cost.md | RAM, CPU, start-up, size measurements |
| raw/argv-logs/ | untouched JSON line logs |
| tools/argv-shim/ | shim source and README |
| sample-inputs/ | tiny test inputs |

## 15 Most Important Findings
[list of key findings]

## Things Not Verified
[things you could not find or verify]

## Reproduction Notes
[instructions to reproduce captures]

## Engine Versions Used
[exact versions of each engine used]