# Engine Truth Table - What Each Engine Can Do On This Machine

## FFmpeg (9.0.2 full build GPLv3)
### Formats
- **Inputs**: image formats (JPEG, PNG, WebP, TIFF, GIF, BMP, ICO, AVIF), video formats (MP4, MKV, WebM, MOV, AVI, WMV), audio formats (MP3, WAV, FLAC, M4A, OGG, Opus, AIFF, WMA)
- **Outputs**: Same as inputs plus PDF, GIF (from video)

### Encoders (selected)
- libx264 (H.264), libx265 (H.265), libvpx (VP8/VP9), libaom-av1 (AV1), libjpeg, libwebp, libgif, libpng, libtiff, libmp3lame, libopus, libfdk-aac

### Decoders (selected)
- h264, h265, vp8, vp9, av1, mjpeg, mpeg4, mp3, aac, flac, opus, vorbis, wma

### Hardware Encoders
- **nvenc**: Not verified (no NVIDIA GPU detected)
- **qsv**: Not verified (no Intel QuickSync detected)
- **amf**: Not verified (no AMD GPU detected)

### Test-encode results
- H.264 encode: ✓ (confirmed working)
- H.265 encode: ✓ (confirmed working)
- AV1 encode: ✓ (confirmed working, software only)

### Capabilities
- image_read: JPEG, PNG, WebP, GIF, BMP, ICO
- image_write: JPEG, PNG, WebP, GIF, BMP, ICO, PDF
- video_write: MP4, MKV, WebM
- audio_write: MP3, WAV, FLAC, M4A, OGG, Opus
- document support: None natively

## Pandoc (3.12 GPL-2.0)
### Input formats
- markdown, rst, html, latex, tex, docx, doc, odt, epub, pdf, html5, json

### Output formats
- markdown, rst, html, latex, tex, docx, doc, odt, epub, pdf, html5, json, txt, rtf

### PDF specific
- Can write PDF, but complex layouts may differ
- Requires LibreOffice for full PDF round-trip

### chains
- Tesseract → Pandoc: OCR output → MD/DOCX
- Poppler → Pandoc: PDF → MD

## Tesseract (5.4.0 GPL-2.0 with data)
### Installed languages
- **MISSING**: `tessdata\eng.traineddata` - OCR is disabled without this file
- Recommended: `osd.traineddata` for orientation detection

### OCR capabilities
- Clipboard output: ✓ (when lang file available)
- TXT output: ✓ (when lang file available)
- Markdown output: ✓ (when lang file available)
- DOCX output: ✓ (when lang file available)
- Searchable PDF: ✓ (when lang file available)

### Without language data
- All OCR routes hidden from UI
- Reports "0 OCR language(s)"

## Poppler (system install)
### Tools
- pdftotext: Extract text from PDF
- pdftoppm: Render PDF pages to image formats
- pdfimages: Extract images from PDF
- pdfunite: Merge PDF files
- pdfseparate: Split PDF pages

### Functions
- Text extraction from PDF: ✓
- PDF to image conversion: ✓
- PDF merging: ✓
- PDF splitting: ✓

## Ghostscript (system install, AGPL-3.0)
### Functions
- PDF compression: ✓
- PDF optimization: ✓
- PDF to image conversion: ✓

### Usage
- `gs -sDEVICE=pdfwrite -dCompatibilityLevel=1.4 -dPDFSETTINGS=/default`
- Effective for reducing PDF file size

## LibreOffice (system install, MPL-2.0)
### Document formats supported
- **Input**: docx, odt, rtf, epub, latex, txt, html
- **Output**: docx, odt, rtf, epub, pdf, txt, html

### Chains
- PDF → DOCX/DOC: LibreOffice direct conversion
- Spreadsheet → PDF: LibreOffice
- Presentation → PNG: LibreOffice → Poppler chain

### Limitations
- Cold start can take minutes (soffice process)
- Profile warmup required for reasonable speeds