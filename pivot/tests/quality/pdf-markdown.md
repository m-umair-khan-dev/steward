<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# PDF to Markdown: Pivot's converter, pdf_oxide and unpdf

Written by `make pdf-markdown-review` (tests/quality/pdf_markdown.py),
which says how each score is measured. – means not measured (no
headings or tables in the answer, or a real PDF whose structure is
not known).

| PDF | Converter | Words | Clean | Order | Headings | Tables |
|---|---|---|---|---|---|---|
| tables | pivot | 100.0 | 100.0 | 100.0 | 0.0 | 0.0 |
| tables | pdf_oxide | 100.0 | 100.0 | 84.2 | 100.0 | 100.0 |
| tables | unpdf | 100.0 | 100.0 | 55.3 | 0.0 | 0.0 |
| tables | shipped | 100.0 | 100.0 | 84.2 | 100.0 | 100.0 |
| lists | pivot | 100.0 | 100.0 | 100.0 | 100.0 | – |
| lists | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | – |
| lists | unpdf | 100.0 | 100.0 | 100.0 | 0.0 | – |
| lists | shipped | 100.0 | 100.0 | 100.0 | 100.0 | – |
| headers | pivot | 100.0 | 100.0 | 100.0 | 16.7 | – |
| headers | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | – |
| headers | unpdf | 100.0 | 100.0 | 100.0 | 16.7 | – |
| headers | shipped | 100.0 | 100.0 | 100.0 | 100.0 | – |
| report | pivot | 99.5 | 100.0 | 98.9 | 85.7 | 0.0 |
| report | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 |
| report | unpdf | 100.0 | 100.0 | 100.0 | 14.3 | 98.5 |
| report | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 |
| manual | pivot | 99.7 | 99.8 | 99.5 | 91.9 | 11.9 |
| manual | pdf_oxide | 99.9 | 94.1 | 99.3 | 99.2 | 61.4 |
| manual | unpdf | 94.4 | 97.2 | 84.9 | 35.9 | 31.4 |
| manual | shipped | 99.9 | 94.1 | 99.3 | 99.2 | 61.4 |
| book | pivot | 99.9 | 99.9 | 99.8 | 57.1 | 0.0 |
| book | pdf_oxide | 100.0 | 99.9 | 100.0 | 85.7 | 45.8 |
| book | unpdf | 98.9 | 99.4 | 97.1 | 14.3 | 41.7 |
| book | shipped | 100.0 | 99.9 | 100.0 | 85.7 | 45.8 |
| attention (real) | pivot | 95.8 | 99.8 | 94.6 | – | – |
| attention (real) | pdf_oxide | 99.5 | 97.5 | 94.8 | – | – |
| attention (real) | unpdf | 89.1 | 96.0 | 81.4 | – | – |
| attention (real) | shipped | 99.5 | 97.5 | 94.8 | – | – |
| bert (real) | pivot | 95.3 | 93.6 | 79.6 | – | – |
| bert (real) | pdf_oxide | 99.2 | 97.6 | 97.5 | – | – |
| bert (real) | unpdf | 85.7 | 91.2 | 75.0 | – | – |
| bert (real) | shipped | 99.2 | 97.6 | 97.5 | – | – |
| p501 (real) | pivot | 97.0 | 95.3 | 82.1 | – | – |
| p501 (real) | pdf_oxide | 99.9 | 98.2 | 98.6 | – | – |
| p501 (real) | unpdf | 98.2 | 95.4 | 90.1 | – | – |
| p501 (real) | shipped | 99.8 | 98.2 | 98.5 | – | – |

## Averages

| Converter | Words | Clean | Order | Headings | Tables |
|---|---|---|---|---|---|
| pivot | 98.6 | 98.7 | 95.0 | 58.6 | 3.0 |
| pdf_oxide | 99.8 | 98.6 | 97.2 | 97.5 | 76.8 |
| unpdf | 96.3 | 97.7 | 87.1 | 13.5 | 42.9 |
| shipped | 99.8 | 98.6 | 97.1 | 97.5 | 76.8 |

## Decision

Pivot uses pdf_oxide, through its helper `pivot-pdf-markdown`
(crates/pivot-pdf-markdown), and keeps its own converter for when the
helper is not installed. pdf_oxide finds the headings and tables the
others miss and reads the columns of real papers and forms in order.
Its lower Clean score on the manual is its links, kept as Markdown
links. unpdf loses words on real PDFs and finds few headings.

pdf_oxide keeps a paper's numbered sections ("3.2 Attention"), set in
bold at body size, as bold text; the helper makes them headings, one
level deeper per part of the number ("shipped").
