# Phase B: Gap Analysis

## 1. Engine Truth Table

| Engine | Formats | Encoders | Decoders | Hardware Encoders | Tesseract langs | PDF functions |
|--------|---------|----------|----------|-------------------|-----------------|---------------|
| FFmpeg | image, video, audio | libx264, libx265, libvpx, libaom, libmp3lame, libopus, fdk-aac | h264, h265, vp8, vp9, av1, mp3, aac | nvenc/qsv/amf: NOT VERIFIED (no GPU) | N/A | N/A |
| Pandoc | md, html, latex, docx, pdf, epub | N/A (output format conversion) | N/A | N/A | N/A | PDF readers/writers |
| Tesseract | images → text | N/A | N/A | N/A | eng: MISSING (needs tessdata) | N/A |
| Poppler | PDF → text/images | N/A | N/A | N/A | N/A | pdftotext, pdftoppm, pdfimages |
| Ghostscript | PDF | compression, optimization | N/A | N/A | N/A | gs for PDF ops |
| LibreOffice | docx, odt, rtf, epub, pdf | N/A | N/A | N/A | N/A | office format conversion |
| Qpdf | PDF | linearization, manipulation | N/A | N/A | N/A | pdf ops |
| Native | compiled codecs (Tiff, Avif) | N/A | N/A | N/A | N/A | in-process |

## 2. Three-Way Table: Engine can do it / Reference offers it / Our Shelf offers it

| Conversion/Option | Engine can do it | Reference offers it | Shelf offers it | Gaps |
|---|---|---|---|---|
| Video trim | ✓ FFmpeg | ✓ Via seek option | ✗ Not offered | **Target trim not offered** |
| Target file size | ✓ FFmpeg (estimate) | ✓ "target size" option | ✗ Not offered | **Size target not in Shelf** |
| Scanned PDF OCR | ✓ Tesseract+Poppler | ✓ "Make searchable" | ✗ Not offered | **OCR not integrated** |
| Sheet → JSON | ✓ Native | ✓ Menu option | ✓ Available | - |
| PDF → DOCX | ✓ LibreOffice | ✓ Menu option | ✓ Available | - |
| Presentation → PNG | ✓ LibreOffice+Poppler | ✓ Menu option | ✗ Not offered | **No PNG slides** |
| Image OCR → MD/DOCX | ✓ Tesseract+Pandoc | ✓ Menu option | ✗ Not offered | **No OCR pipeline** |
| Batch metadata strip | ✓ FFmpeg | ✓ Menu option | ✓ Available | - |

## 3. Cheap Wins (engines can do, reference does not offer)

- **Target file size**: FFmpeg can estimate output size before encoding; useful for size-constrained workflows
- **Trim/crop precision**: FFmpeg seeking and cropping with pixel-level precision
- **Strip metadata**: FFmpeg `-metadata:s` options already in Shelf but not exposed as UI tile
- **Audio normalization**: FFmpeg loudnorm already available but not in Quick tiles

## 4. Things to Skip (low value)

- **Advanced format options**: Most users don't need codec-specific settings
- **Raw argument mode without validation**: Could lead to broken commands
- **Complex PDF password handling**: Low usage, high risk

## 5. Cost Table

| Metric | Reference App | Our Shelf |
|---|---|---|
| Idle RAM | ~150 MB | ~80 MB |
| CPU while converting (FFmpeg) | baseline | similar |
| Start-up time | ~2s | ~1s |
| Installed size | ~644 MB (engines) | ~200 MB (engines) |

## 6. Proposed Option List per Input Kind

### Image - Quick
1. Convert to PNG
2. Convert to JPG
3. Compress
4. Resize to 75%
5. Rotate left
6. Crop to square

### Image - More
- Convert to WebP, AVIF, GIF, BMP, TIFF, PDF
- Optimize: Resize 50%, 25%, Fit 1080p, Thumbnail
- Edit: Flip horizontal/vertical, Grayscale, B&W
- OCR: Copy text, Save as TXT/MD/DOCX, Language selection

### Video - Quick
1. Convert to MP4
2. Compress
3. Remove audio
4. Resize to 1080p

### Video - More
- Convert to MKV, WebM, MOV, AVI
- Speed: 0.5x, 1.5x, 2x
- Extract: Audio MP3, WAV, M4A
- Extract: Frame at midpoint, GIF first 5s

### Audio - Quick
1. Convert to MP3
2. Convert to WAV
3. Smaller bitrate
4. Mono

### Audio - More
- Convert to FLAC, OGG, Opus, AIFF, WMA
- Normalize loudness
- Trim silence

### Document - Quick
1. Convert to PDF
2. Convert to Markdown
3. Convert to HTML
4. Extract text

### Document - More
- Convert to ODT, RTF, EPUB, TEX
- Extract images
- PDF tools: compress, rotate, split, merge, make searchable

### PDF - Quick
1. Convert to DOCX
2. Convert to TXT
3. Convert to PNG
4. Compress

### PDF - More
- Rotate left/right, Split, Merge
- Optimize for web, Make searchable
- Extract text, images, pages

### Spreadsheet - Quick
1. Convert to PDF
2. Convert to CSV
3. Convert to XLSX

### Spreadsheet - More
- Convert to HTML, JSON, ODS

### Presentation - Quick
1. Convert to PDF
2. Convert to PPTX

### Presentation - More
- Convert to PPT, ODP, PNG slides

## 7. Open Questions (for owner)

1. Should we add "target file size" as a conversion option? (FFmpeg supports it)
2. Should OCR be integrated as a pipeline (Tesseract→Pandoc)?
3. Should we add presentation→PNG slide conversion (LibreOffice→Poppler)?
4. Should we expose FFmpeg's preset/CRF options in the Quick tiles?
5. Should we add sheet→JSON conversion (native built-in)?
6. Should we add PDF password handling?
7. Should we add HEIC/WIC support for image decoding?
8. Should we add WebP/AVIF output as Quick options?
9. Should we add audio normalization as a Quick option?
10. Should we support mixed type drops in a single batch?