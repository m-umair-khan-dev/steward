<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# P6 quality review: what was looked at

P6's gate: Pivot's document and PDF work reviewed on a fixed set of real
documents, with the results recorded. The numbers are in
[results.md](results.md), written by `make quality`; this page records what
a person looked at in the results and what changed because of it.

Reviewed on 2026-12-29, Ubuntu 26.10 dev image, on the Dell Precision 7560
(engines: Ghostscript 10.07, qpdf, Poppler, Pandoc, LibreOffice 26.2,
Tesseract).

## The set

Eleven documents, each from a fixed commit or version, checked by SHA-256
(documents.json): a LaTeX research paper with figures and tables (arXiv
1706.03762v7), Pandoc's DOCX test files for lists, tables and headings, the
Pandoc manual as a long Markdown document, Apache POI's sample Word, Excel
and PowerPoint files in both old and new formats, and a whole book as EPUB
(Project Gutenberg #11). None is kept in the repository.

## Found and fixed

| What | Found by | Fix |
|---|---|---|
| **Compress removed every figure** of the paper's attention pages. Ghostscript's presets turn colours into sRGB, fail on those drawings ("error executing PDF token") and leave them out without failing. Most of the size it saved was the missing figures. | Text kept 95.6%, then the page pictures | Colours are kept as they are (`ColorConversionStrategy=LeaveColorUnchanged`). The paper now keeps 99.7% of its words and every figure, at 1.2 MB from 2.1 MB. PDF/A was checked the same way and kept everything. |
| PDF to Markdown made the paper's vertical arXiv stamp a top-level heading, merged into a body line, and the turned labels inside figures into junk headings | Reading the Markdown | Turned text (which pdftohtml gives no width) is left out. This is why the paper's Markdown, Word, OpenDocument, EPUB and HTML keep 95.8% of its words: the 195 left out are the figures' turned labels and the stamp, checked word by word. |
| A figure's title drawn over a heading became one line | Reading the Markdown | Text in the same place across is kept on separate lines; heading lines join only at the same size. |
| "English-to-German" broken across lines became "Englishto-German" | Reading the Markdown | A hyphen stays when the next part is a compound. |
| Office files set in Calibri and Cambria were laid out in DejaVu, which is wider, so lines broke in other places | The page pictures | Pivot's .deb recommends Carlito, Caladea and Liberation, which are as wide as Calibri, Cambria, Arial and Times. |
| The first CSV export from Excel quoted every cell (newer LibreOffice does so unless told not to) | The engine tests on the Dell | The export filter quotes only cells that need it. |

## Looked at and found right

- **Word to PDF** (lists.docx, tables.docx): nested numbered and bulleted
  lists keep their levels and numbering (1, 2, a, b); the table with a
  header row keeps its bold header, banded rows and borders; tables with
  several paragraphs per cell keep them.
- **PowerPoint to PDF** (pptx and old ppt): one page per slide, title and
  subtitle sizes, and coloured italic text kept.
- **Excel to PDF and ODS**: both sheets, the red text and the formula
  (stored as a formula in ODS, as its value in the PDF).
- **PDF to Markdown, Word, OpenDocument, EPUB and HTML**: the paper's
  section headings 1–7 and References become headings; paragraphs run
  across pages; authors and the abstract come through. Equations become
  their characters in reading order, which is all a text format can hold;
  tables become lines of text, not tables.
- **EPUB to Word, Markdown, HTML and text**: the whole book, 99.4–99.5% of
  its words; what is missing is the Gutenberg licence page's markup.
- **Split, Organize, Merge**: page counts right; Organize's turned page is
  turned and its order right.

## Known limits, recorded

- **CSV holds one sheet.** A workbook's other sheets are not in a CSV
  (47% of the sample's words); converting to ODS or XLSX keeps them all.
- **Tables in a PDF** become text in reading order when converted to
  Markdown or Word; their rows and columns are not rebuilt.
- **Old Office files** (.doc, .xls, .ppt) are measured against Pivot's own
  PDF of them, since nothing else in the image reads them: their figures
  say the results agree, not that nothing was lost. The page pictures were
  compared with the newer formats' and matched.
