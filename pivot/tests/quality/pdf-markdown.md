<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# PDF to Markdown: Pivot's converter, pdf_oxide and what Pivot ships

Written by `make pdf-markdown-review` (tests/quality/pdf_markdown.py),
which says how each score is measured. – means not measured (no
headings or tables in the answer, or a real PDF whose structure is
not known). The helper's rules were worked out on the tuning set
and checked on the held-out set.

## Tuning

| PDF | Converter | Words | Clean | Order | Headings | Levels | Tables |
|---|---|---|---|---|---|---|---|
| tables | pivot | 100.0 | 100.0 | 84.2 | 0.0 | – | 0.0 |
| tables | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 |
| tables | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 |
| lists | pivot | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| lists | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| lists | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| headers | pivot | 100.0 | 100.0 | 100.0 | 16.7 | 100.0 | – |
| headers | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| headers | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| report | pivot | 99.5 | 100.0 | 98.9 | 85.7 | 100.0 | 0.0 |
| report | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 |
| report | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 |
| manual | pivot | 99.6 | 99.8 | 99.4 | 37.4 | 41.7 | 0.0 |
| manual | pdf_oxide | 99.5 | 99.8 | 99.2 | 100.0 | 99.6 | 97.7 |
| manual | shipped | 99.5 | 99.8 | 99.2 | 100.0 | 99.6 | 97.7 |
| book | pivot | 99.9 | 99.9 | 99.8 | 89.5 | 100.0 | 0.0 |
| book | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | 95.8 |
| book | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | 95.8 |
| attention (real) | pivot | 95.8 | 99.8 | 94.6 | – | – | – |
| attention (real) | pdf_oxide | 99.5 | 99.7 | 95.1 | – | – | – |
| attention (real) | shipped | 99.5 | 99.7 | 95.1 | – | – | – |
| bert (real) | pivot | 95.3 | 93.6 | 79.6 | – | – | – |
| bert (real) | pdf_oxide | 99.2 | 98.7 | 97.6 | – | – | – |
| bert (real) | shipped | 99.2 | 98.7 | 97.6 | – | – | – |
| p501 (real) | pivot | 97.0 | 95.3 | 82.1 | – | – | – |
| p501 (real) | pdf_oxide | 99.9 | 99.9 | 98.7 | – | – | – |
| p501 (real) | shipped | 99.8 | 99.9 | 98.6 | – | – | – |

## Held out

| PDF | Converter | Words | Clean | Order | Headings | Levels | Tables |
|---|---|---|---|---|---|---|---|
| block quotes | pivot | 100.0 | 100.0 | 100.0 | 0.0 | – | – |
| block quotes | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| block quotes | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| formatting | pivot | 100.0 | 100.0 | 100.0 | – | – | – |
| formatting | pdf_oxide | 100.0 | 100.0 | 100.0 | – | – | – |
| formatting | shipped | 100.0 | 100.0 | 100.0 | – | – | – |
| numbered | pivot | 100.0 | 100.0 | 100.0 | 0.0 | – | – |
| numbered | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| numbered | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| list in table | pivot | 100.0 | 100.0 | 84.6 | – | – | 0.0 |
| list in table | pdf_oxide | 100.0 | 100.0 | 100.0 | – | – | 100.0 |
| list in table | shipped | 100.0 | 100.0 | 100.0 | – | – | 100.0 |
| definitions | pivot | 100.0 | 100.0 | 100.0 | – | – | – |
| definitions | pdf_oxide | 100.0 | 100.0 | 100.0 | – | – | – |
| definitions | shipped | 100.0 | 100.0 | 100.0 | – | – | – |
| lists 2 | pivot | 100.0 | 100.0 | 100.0 | – | – | – |
| lists 2 | pdf_oxide | 100.0 | 100.0 | 100.0 | – | – | – |
| lists 2 | shipped | 100.0 | 100.0 | 100.0 | – | – | – |
| one-row table | pivot | 100.0 | 100.0 | 100.0 | – | – | 0.0 |
| one-row table | pdf_oxide | 100.0 | 100.0 | 100.0 | – | – | 100.0 |
| one-row table | shipped | 100.0 | 100.0 | 100.0 | – | – | 100.0 |
| anchors | pivot | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| anchors | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| anchors | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| rust chapter | pivot | 100.0 | 99.8 | 99.8 | 23.1 | 100.0 | 0.0 |
| rust chapter | pdf_oxide | 100.0 | 99.8 | 99.9 | 100.0 | 100.0 | 100.0 |
| rust chapter | shipped | 100.0 | 99.8 | 99.9 | 100.0 | 100.0 | 100.0 |
| gpl | pivot | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| gpl | pdf_oxide | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| gpl | shipped | 100.0 | 100.0 | 100.0 | 100.0 | 100.0 | – |
| nist-800-63b (real) | pivot | 93.7 | 99.9 | 91.6 | – | – | – |
| nist-800-63b (real) | pdf_oxide | 99.5 | 99.4 | 97.1 | – | – | – |
| nist-800-63b (real) | shipped | 94.0 | 99.7 | 92.1 | – | – | – |
| fw4 (real) | pivot | 99.7 | 99.9 | 93.7 | – | – | – |
| fw4 (real) | pdf_oxide | 99.9 | 99.8 | 98.0 | – | – | – |
| fw4 (real) | shipped | 99.6 | 99.8 | 97.9 | – | – | – |
| sed (real) | pivot | 100.0 | 100.0 | 98.7 | – | – | – |
| sed (real) | pdf_oxide | 100.0 | 99.9 | 99.5 | – | – | – |
| sed (real) | shipped | 98.3 | 99.9 | 97.5 | – | – | – |
| gpt3 (real) | pivot | 99.8 | 99.8 | 97.2 | – | – | – |
| gpt3 (real) | pdf_oxide | 99.8 | 99.8 | 97.4 | – | – | – |
| gpt3 (real) | shipped | 99.8 | 99.8 | 97.4 | – | – | – |

## Averages

| Set | Converter | Words | Clean | Order | Headings | Levels | Tables |
|---|---|---|---|---|---|---|---|
| tuning | pivot | 98.6 | 98.7 | 93.2 | 54.9 | 88.3 | 0.0 |
| tuning | pdf_oxide | 99.8 | 99.8 | 99.0 | 100.0 | 99.9 | 98.4 |
| tuning | shipped | 99.8 | 99.8 | 98.9 | 100.0 | 99.9 | 98.4 |
| held out | pivot | 99.5 | 100.0 | 97.5 | 44.6 | 100.0 | 0.0 |
| held out | pdf_oxide | 99.9 | 99.9 | 99.4 | 100.0 | 100.0 | 100.0 |
| held out | shipped | 99.4 | 99.9 | 98.9 | 100.0 | 100.0 | 100.0 |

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
