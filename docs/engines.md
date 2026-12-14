# Engines

TaskbarIsland runs conversions by launching **local executables** as child
processes. There is no network access, no download and no telemetry: every
engine must already be present on disk under `ENGINES_DIR`.

## Where the engines come from

| Build | `ENGINES_DIR` resolves to |
| --- | --- |
| Installed (shipped) | `{app}\engines` next to `taskbar-island.exe` |
| Dev / test | `$TBI_ENGINES_DIR` if set, else `%LOCALAPPDATA%\Filee\engines` |

When installed, the engines arrive **through Setup itself** (v0.13.2 merged the
old separate converters pack into the single installer): the wizard's
components page offers FFmpeg, Pandoc and Tesseract, and `installer\engines.iss`
downloads only the ones the user keeps ticked — from the pinned `engines-v1`
release, one zip per engine — checks each against the SHA-256 compiled into the
script and unpacks it with Windows' own `tar.exe`. Nothing third-party is
packed into `TaskbarIsland-Setup.exe`, so the installer stays ~4 MB and the
artifact that gets code-signed contains only our own files
(`docs/signing.md`). The app works without the engines; see
`THIRD_PARTY_LICENSES.md`.

Installer-side only: `/NOENGINES` skips every fetch (for unattended installs
that must stay offline), a failed download or hash mismatch asks before
continuing in an interactive run and aborts a silent one, and a modify run
(the tray's **Manage engines…**) restores the engine selection recorded by the
previous install.

### Bumping or adding an engine

1. Zip the engine folder exactly as it sits in `ENGINES_DIR` (contents at the
   root of the zip, no wrapper folder) and upload it as `<name>.zip` to the
   pinned payload release — currently
   [`engines-v1`](https://github.com/NyX-cod3r/taskbar-island/releases/tag/engines-v1).
2. Update that engine's size line and `EngineSha<Name>` in
   `installer\engines.iss` (the SHA-256 of the new archive). A mismatch never
   reaches `{app}`.
3. Offer it in `[Components]` — an engine with no archive is not offered at
   all, which is why LibreOffice, Poppler, qpdf and Ghostscript are absent.

The resolver (`src/engines`) tolerates small layout differences by probing
known sub-folders instead of assuming one exact path (see
"Expected layout" below), so a portable zip extracted with or without an extra
wrapper directory still works.

## Inventory (checked 2026-11-08; tessdata added 2026-12-15)

Root inspected: `C:\Users\satya\AppData\Local\Filee\engines` — 280 files,
644 MB.

| Engine | Present | Executable | Version | License |
| --- | --- | --- | --- | --- |
| FFmpeg | yes | `ffmpeg\bin\ffmpeg.exe` (+ `ffprobe`, `ffplay`, DLLs) | 9.0.2 full build (gyan.dev), `--enable-gpl --enable-version3` → **GPLv3** | GPL-3.0 (this build) |
| Pandoc | yes | `pandoc\pandoc.exe` (235 MB, single file + MANUAL/COPYING) | 3.12 | GPL-2.0 |
| Tesseract | yes | `tesseract\tesseract.exe` + ~70 DLLs | 5.4.0.20240606 (leptonica 1.84.1) | Apache-2.0 |
| Tesseract data | **yes** (shipped since v0.13.2) | `tesseract\tessdata\eng.traineddata` (3.9 MB) | `tessdata_fast` 4.1.0 | see below |
| LibreOffice | **MISSING** | `libreoffice\program\soffice.exe` | — | MPL-2.0 |
| Poppler | **MISSING** | `poppler\Library\bin\pdftoppm.exe` … | — | GPL-2.0/3.0 |
| qpdf | **MISSING** | `qpdf\bin\qpdf.exe` | — | Apache-2.0 |
| Ghostscript | **MISSING** | `ghostscript\bin\gswin64c.exe` | — | **AGPL-3.0** |

Nothing else exists in the root (plus an empty `.downloads\` folder). A
machine-wide search for `soffice.exe`, `pdftoppm.exe`, `qpdf.exe`,
`gswin64c.exe` and `*.traineddata` on C:, D: and E: found none — the four new
engines have to be placed into `ENGINES_DIR` by the owner (and added to the
`engines-v1` release to be offered by Setup); the app itself never downloads
anything.

## Expected layout

Each engine folder may be extracted exactly as below or inside one extra
wrapper directory (the resolver searches known sub-folders):

```
ENGINES_DIR\
├── ffmpeg\bin\ffmpeg.exe (+ DLLs)
├── pandoc\pandoc.exe
├── tesseract\
│   ├── tesseract.exe (+ DLLs)
│   └── tessdata\
│       ├── eng.traineddata     ← required for OCR
│       └── osd.traineddata     ← optional (orientation/script detection)
├── libreoffice\program\soffice.exe (+ LibreOffice program files)
├── poppler\Library\bin\
│   ├── pdftoppm.exe  pdftotext.exe  pdfimages.exe
│   ├── pdfseparate.exe  pdfunite.exe  (+ DLLs)
├── qpdf\bin\qpdf.exe
└── ghostscript\bin\
    ├── gswin64c.exe
    ├── lib\        (Ghostscript libraries)
    └── Resource\   (Init, Font, ICC profiles …)
```

### Missing right now (what the owner needs to drop in)

1. **`tesseract\tessdata\eng.traineddata`** — **shipped since v0.13.2**: it
   is inside `tesseract.zip` on the `engines-v1` release, so an install that
   ticks Tesseract gets OCR (English). Without it OCR reports "0 OCR
   language(s)" and every OCR route (scanned PDF → text/DOCX, "Make
   searchable", image → text) is hidden — which is what a *dev* payload
   without the file still shows. `osd.traineddata` recommended too.
   (Source: the `tessdata_fast` / `tessdata_best` repositories,
   `eng.traineddata`.)
2. **LibreOffice** — portable/extracted so that
   `libreoffice\program\soffice.exe` exists.
3. **Poppler** — Windows build so that
   `poppler\Library\bin\pdftoppm.exe`, `pdftotext.exe`, `pdfimages.exe`,
   `pdfseparate.exe`, `pdfunite.exe` and their DLLs exist.
4. **qpdf** — so that `qpdf\bin\qpdf.exe` exists.
5. **Ghostscript** — so that `ghostscript\bin\gswin64c.exe` exists with its
   `lib\` and `Resource\` folders.

An engine that is absent is not an error: its options are simply hidden from
the UI (design system §3 rules), and golden tests skip it with a printed skip
line.

### v0.13 recipe visibility (what the probe hides today)

The registry (`assets/recipes/`, 114 recipes across 8 files) hides — never
disables — every recipe whose `requires` is not probed. On this machine
(native + ffmpeg full build + pandoc installed, tesseract installed with
**0 languages**, no LibreOffice/Poppler/qpdf/Ghostscript) **37 of 114 are
hidden, 77 show**:

| Missing / empty | Hidden recipes |
| --- | --- |
| Ghostscript | 1 — `pdf.compress` |
| qpdf | 7 — `pdf.merge`, `pdf.extract.page`, `pdf.rotate`, `pdf.decrypt`, `pdf.repair`, `pdf.linearize`, `pdf.split` |
| Poppler | 7 — `pdf.separate.page`, `pdf.to.txt`, `pdf.page.to.png`, `pdf.page.to.jpg`, `pdf.to.md`, `pdf.extract.images`, `present.to.png` (that last one needs LibreOffice **and** Poppler) |
| LibreOffice | 16 — `doc.docx.to.pdf`, `doc.to.doc`, `pdf.to.docx`, `pdf.to.odt`, `present.to.pdf`, `present.to.pptx`, `present.to.ppt`, `present.to.odp`, `present.to.png`, `sheet.to.pdf`, `sheet.to.csv`, `sheet.to.xlsx`, `sheet.to.ods`, `sheet.to.xls`, `sheet.to.html`, `sheet.to.tsv` |
| Tesseract with **0 languages** | 7 — every `ocr.*` recipe (`requires: any-language` means "the probe found at least one language"; the MD/DOCX chains hide whole because their Tesseract phase cannot run even though Pandoc is installed) |
| FFmpeg encoder | per recipe — e.g. `image.to.avif` needs `libaom-av1` (this machine's full build has it, so nothing is hidden here today) |

Dropping an engine into `ENGINES_DIR` reveals its recipes on the next probe —
an engine file's new size/mtime is detected without polling, no restart and no
code change.

## Process rules (all engines)

- No shell ever: argv arrays only, `CREATE_NO_WINDOW`.
- A file name starting with `-` is passed as `.\name`.
- Job Object with `KILL_ON_JOB_CLOSE`; captured output capped; low priority
  class; per-job timeout (LibreOffice 180 s, others scaled by input size).
- One temp directory per job; results are written next to the original
  (never overwrite, atomic temp-then-rename, original untouched).
- Cancel kills the process tree and removes the temp directory.

Engine-specific rules (LibreOffice private profile, Ghostscript `-dSAFER`,
scanned-PDF OCR routing, HEIC/WIC probing) are documented with the code in
`src/engines` once B1 lands.
