# Capability Matrix

## Input Type × Output Type × Option Matrix

### Legend
- `✓` = works
- `✗` = not offered
- `†` = needs engine X
- `‡` = needs hardware

### Image × Image (same type, different format)

| Output \ Target | PNG | JPG | WebP | AVIF | GIF | BMP | TIFF | ICO | PDF |
|-----------------|-----|-----|------|------|-----|-----|------|-----|-----|
| **PNG** | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **JPG** | † FFmpeg | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **WebP** | † FFmpeg | † FFmpeg | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **AVIF** | † FFmpeg | † FFmpeg | † FFmpeg | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **GIF** | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | ✓ (from video) | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **BMP** | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | ✓ | † FFmpeg | † FFmpeg | † FFmpeg |
| **TIFF** | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | ✓ | † FFmpeg | † FFmpeg |
| **ICO** | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | ✓ | † FFmpeg |
| **PDF** | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | ✓ |

### Image × Other Types

| Image → | Video | Audio | Document | PDF |
|---------|-------|-------|----------|-----|
| **PNG→MP4** | † FFmpeg | N/A | N/A | N/A |
| **PNG→MP3** | † FFmpeg (extract) | † FFmpeg | N/A | N/A |
| **PNG→PDF** | † FFmpeg | N/A | N/A | † FFmpeg |
| **PNG→DOCX** | N/A | N/A | † Pandoc (via image) | N/A |

### Video × Video

| Output \ Target | MP4 | MKV | WebM | AVI | MOV |
|-----------------|-----|-----|------|-----|-----|
| **MP4** | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **MKV** | † FFmpeg | ✓ | † FFmpeg | † FFmpeg | † FFmpeg |
| **WebM** | † FFmpeg | † FFmpeg | ✓ | † FFmpeg | † FFmpeg |
| **AVI** | † FFmpeg | † FFmpeg | † FFmpeg | ✓ | † FFmpeg |
| **MOV** | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | ✓ |

### Video → Audio

| Video → Audio | MP3 | WAV | FLAC | M4A | OGG |
|---------------|-----|-----|------|-----|-----|
| **Extract audio** | ✓ FFmpeg | ✓ FFmpeg | ✓ FFmpeg | ✓ FFmpeg | ✓ FFmpeg |

### Audio × Audio

| Output \ Target | MP3 | WAV | FLAC | M4A | OGG | Opus | AIFF | WMA |
|-----------------|-----|-----|------|-----|-----|------|------|-----|
| **MP3** | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **WAV** | † FFmpeg | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |
| **FLAC** | † FFmpeg | † FFmpeg | ✓ | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg | † FFmpeg |

### Document × Document

| Output \ Target | PDF | MD | HTML | TXT | EPUB | ODT | RTF | DOCX | DOC |
|-----------------|-----|----|----|-----|------|-----|-----|------|-----|
| **PDF** | ✓ LibreOffice | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc |
| **MD** | † LibreOffice | ✓ | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc |
| **HTML** | † LibreOffice | † Pandoc | ✓ | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc |
| **TXT** | † Poppler | † Pandoc | † Pandoc | ✓ | † Pandoc | † Pandoc | † Pandoc | † Pandoc | † Pandoc |

### PDF × Document

| Output \ Target | DOCX | ODT | TXT | MD | PNG | JPG |
|-----------------|------|-----|-----|----|-----|-----|
| **DOCX** | ✓ LibreOffice | † LibreOffice | † Poppler→Pandoc | † Poppler→Pandoc | † Poppler+FFmpeg | † Poppler+FFmpeg |
| **ODT** | † LibreOffice | ✓ LibreOffice | N/A | N/A | N/A | N/A |
| **TXT** | † Poppler→Pandoc | N/A | ✓ pdftotext | † Poppler→Pandoc | N/A | N/A |
| **MD** | † Poppler→Pandoc | N/A | † Poppler→Pandoc | ✓ Poppler→Pandoc | N/A | N/A |

### Spreadsheet × Spreadsheet

| Output \ Target | PDF | CSV | XLSX | ODS | HTML | JSON |
|-----------------|-----|-----|------|-----|------|------|
| **PDF** | ✓ LibreOffice | N/A | † LibreOffice | † LibreOffice | † Pandoc | N/A |
| **CSV** | N/A | ✓ Pandoc | N/A | N/A | † Pandoc | N/A |
| **XLSX** | † LibreOffice | N/A | ✓ Pandoc | † Pandoc | † Pandoc | N/A |

### Presentation × Presentation

| Output \ Target | PDF | PPTX | PPT | ODP | PNG |
|-----------------|-----|------|-----|-----|-----|
| **PDF** | ✓ LibreOffice | † LibreOffice | † Pandoc | † Pandoc | † LibreOffice→Poppler |
| **PPTX** | † LibreOffice | ✓ Pandoc | ✓ Pandoc | † Pandoc | † LibreOffice→Poppler |
| **PPT** | † LibreOffice | † Pandoc | ✓ Pandoc | † Pandoc | † LibreOffice→Poppler |

### Multi-file Operations

| Operation | PDF | ZIP | Batch Convert | Batch Resize | Batch Compress |
|-----------|-----|-----|---------------|--------------|----------------|
| **Merge to PDF** | ✓ FFmpeg | N/A | N/A | N/A | N/A |
| **ZIP archive** | N/A | ✓ Native | N/A | N/A | N/A |
| **Batch convert** | ✓ FFmpeg | N/A | ✓ FFmpeg | ✓ FFmpeg | ✓ FFmpeg |
| **Batch resize** | N/A | N/A | ✓ FFmpeg | ✓ FFmpeg | N/A |
| **Batch compress** | N/A | N/A | ✓ FFmpeg | ✓ FFmpeg | ✓ FFmpeg |