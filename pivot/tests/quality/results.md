<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# P6 quality review: numbers

Written by `make quality` (tests/quality/review.py). The documents are
listed in review.py with where each comes from; their SHA-256 sums are
in documents.json. **Text kept** is the share of the source's words
found in the result, read back by another program. The person's
review of layout, tables and pictures is in [review.md](review.md).

| Document | Made | Text kept | Pages | Size | Time |
|---|---|---|---|---|---|
| attention.pdf | txt | 99.7% |  | 58 KB from 2163 KB | 0.5 s |
| attention.pdf | md | 99.5% |  | 41 KB from 2163 KB | 1.5 s |
| attention.pdf | docx | 99.5% |  | 28 KB from 2163 KB | 1.7 s |
| attention.pdf | odt | 99.5% |  | 24 KB from 2163 KB | 1.7 s |
| attention.pdf | epub | 99.5% |  | 22 KB from 2163 KB | 1.6 s |
| attention.pdf | html | 99.5% |  | 49 KB from 2163 KB | 1.7 s |
| attention.pdf | tool:compress | 99.7% | 15 of 15 | 1202 KB from 2163 KB | 1.1 s |
| attention.pdf | tool:archive-pdf | 99.7% | 15 of 15 | 1387 KB from 2163 KB | 1.1 s |
| attention.pdf | tool:split-pdf | 100.0% | 15 of 15 | 3145 KB from 2163 KB | 0.5 s |
| attention.pdf | tool:organize-pdf (order=3, 1:90, 2) |  | 3 of 15 | 308 KB from 2163 KB | 0.5 s |
| lists.docx | pdf | 100.0% | 1 of 1 | 27 KB from 4 KB | 0.9 s |
| lists.docx | md | 100.0% |  | 0 KB from 4 KB | 0.4 s |
| lists.docx | odt | 100.0% |  | 13 KB from 4 KB | 1.0 s |
| tables.docx | pdf | 100.0% | 1 of 1 | 35 KB from 4 KB | 0.9 s |
| tables.docx | md | 100.0% |  | 1 KB from 4 KB | 0.4 s |
| tables.docx | html | 100.0% |  | 4 KB from 4 KB | 0.4 s |
| headers.docx | md | 100.0% |  | 0 KB from 3 KB | 0.4 s |
| headers.docx | epub | 100.0% |  | 6 KB from 3 KB | 0.4 s |
| manual.md | docx | 100.0% |  | 146 KB from 305 KB | 1.3 s |
| manual.md | html | 100.0% |  | 390 KB from 305 KB | 1.4 s |
| manual.md | epub | 100.0% |  | 130 KB from 305 KB | 1.4 s |
| manual.md | odt | 100.0% |  | 117 KB from 305 KB | 1.4 s |
| sample.doc | pdf | 100.0% ¹ | 2 of 2 | 22 KB from 26 KB | 0.8 s |
| sample.doc | docx | 100.0% ¹ |  | 5 KB from 26 KB | 0.9 s |
| sample.doc | txt | 100.0% ¹ |  | 0 KB from 26 KB | 0.9 s |
| sample.xlsx | csv | 47.1% |  | 0 KB from 9 KB | 0.9 s |
| sample.xlsx | ods | 100.0% |  | 14 KB from 9 KB | 1.0 s |
| sample.xlsx | pdf | 100.0% | 2 of 2 | 25 KB from 9 KB | 0.9 s |
| sample.xls | pdf | 100.0% ¹ | 2 of 2 | 25 KB from 17 KB | 0.8 s |
| sample.xls | xlsx | 100.0% ¹ |  | 8 KB from 17 KB | 0.9 s |
| sample.xls | csv | 47.1% ¹ |  | 0 KB from 17 KB | 0.8 s |
| sample.pptx | pdf | 100.0% | 2 of 2 | 23 KB from 46 KB | 1.0 s |
| sample.pptx | odp | 100.0% |  | 22 KB from 46 KB | 1.1 s |
| sample.ppt | pdf | 100.0% ¹ | 2 of 2 | 36 KB from 122 KB | 0.8 s |
| sample.ppt | pptx | 100.0% ¹ |  | 15 KB from 122 KB | 0.8 s |
| alice.epub | docx | 99.4% |  | 185 KB from 185 KB | 0.8 s |
| alice.epub | md | 99.5% |  | 175 KB from 185 KB | 0.7 s |
| alice.epub | html | 99.4% |  | 321 KB from 185 KB | 0.8 s |
| alice.epub | txt | 99.4% |  | 167 KB from 185 KB | 0.7 s |

¹ Measured against Pivot's own PDF of the old Office file, so it says the
results agree with each other, not that nothing was lost.
