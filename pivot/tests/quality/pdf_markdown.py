# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PDF to Markdown, measured: Pivot's own converter (Poppler's pdftohtml and
pdf_markdown.rs), pdf_oxide as it comes, and what Pivot ships (pdf_oxide
through its helper, crates/pivot-pdf-markdown), on PDFs whose right answer
is known and on real ones.

PDFs with a known answer are made here by LibreOffice (through Pivot) from
documents whose text, headings and tables are known: Pandoc's Word test
files, the Pandoc manual, a whole book, a chapter of the Rust book, the GPL
and a report written for this (report-source.md). Real PDFs (papers, a
government standard, tax forms, a software manual) have no answer but their
own text, read by pdftotext, without their running headers and footers
(which are left out of every Markdown too, see running_lines).

The PDFs come in two sets. The helper's rules are worked out on the first
("tuning") and checked on the second ("held out"), which they were not
written for, so a rule that only fits the first shows there.

Both the answer and the Markdown are read by Pandoc into the same document
tree, and every score comes from those trees: text in reading order with
tables read row by row and cell by cell, headings with their levels, and
table cells. How a format draws a table or a link does not count.

Scores, each from 0 to 100:

- words: the answer's words found in the Markdown (with repeats);
- clean: the Markdown's words found in the answer (junk lowers it);
- order: the answer's pairs of neighbouring words found as neighbours in
  the Markdown, which falls when lines, columns or pages come out mixed;
- headings: the answer's headings found as Markdown headings (known
  answers only);
- levels: of those, the ones at the right level relative to the others
  (the answer's levels and the Markdown's, each ranked from the top);
- tables: the answer's table cells found as cells of Markdown tables
  (known answers with tables only).

Run with `make pdf-markdown-review` (in Docker; pdf_oxide as it comes is
built from spikes/pdf-markdown-candidates). Writes pdf-markdown.md beside
this.
"""

import collections
import json
import os
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import review  # noqa: E402  (the shared readers and downloads)

HERE = Path(__file__).resolve().parent
OUT = review.OUT.parent / "pdf-markdown"
CANDIDATES = "/var/cache/cargo-target/spike/release/pdf-markdown-candidates"
HELPER = "/var/cache/cargo-target/debug/pivot-pdf-markdown"
PANDOC = review.PANDOC
RUST_BOOK = "https://raw.githubusercontent.com/rust-lang/book/0dc9b6b273e51160f839868c1b8287a4e4221cec"

# name, URL, where it comes from and its licence. Downloaded when the
# review runs, into its cache; none is kept in the repository.
EXTRA = [
    ("bert.pdf", "https://aclanthology.org/N19-1423.pdf",
     "ACL Anthology N19-1423 (CC BY 4.0), two columns with tables"),
    ("p501.pdf", "https://www.irs.gov/pub/irs-pdf/p501.pdf",
     "IRS Publication 501 (US government, public domain), many tables"),
    ("block_quotes.docx", f"{PANDOC}/test/docx/block_quotes.docx", "Pandoc's test files (GPL-2.0-or-later)"),
    ("inline_formatting.docx", f"{PANDOC}/test/docx/inline_formatting.docx", "Pandoc's test files"),
    ("numbered_header.docx", f"{PANDOC}/test/docx/numbered_header.docx", "Pandoc's test files"),
    ("table_with_list_cell.docx", f"{PANDOC}/test/docx/table_with_list_cell.docx", "Pandoc's test files"),
    ("definition_list.docx", f"{PANDOC}/test/docx/definition_list.docx", "Pandoc's test files"),
    ("lists_continuing.docx", f"{PANDOC}/test/docx/lists_continuing.docx", "Pandoc's test files"),
    ("table_one_row.docx", f"{PANDOC}/test/docx/table_one_row.docx", "Pandoc's test files"),
    ("nested_anchors_in_header.docx", f"{PANDOC}/test/docx/nested_anchors_in_header.docx", "Pandoc's test files"),
    ("rust-data-types.md", f"{RUST_BOOK}/src/ch03-02-data-types.md",
     "The Rust Programming Language, chapter 3.2 (MIT or Apache-2.0), tables and code"),
    ("gpl-3.0.md", "https://www.gnu.org/licenses/gpl-3.0.md",
     "The GNU GPL version 3 (may be copied verbatim), numbered sections"),
    ("nist-800-63b.pdf", "https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-63b.pdf",
     "NIST SP 800-63B (US government, public domain), a standard with numbered sections and tables"),
    ("fw4.pdf", "https://www.irs.gov/pub/irs-pdf/fw4.pdf",
     "IRS Form W-4 (US government, public domain), a form"),
    ("sed.pdf", "https://www.gnu.org/software/sed/manual/sed.pdf",
     "GNU sed's manual (GFDL), a Texinfo manual"),
    ("gpt3.pdf", "https://arxiv.org/pdf/2005.14165v4",
     "arXiv 2005.14165v4, a long paper with many tables"),
]

# (case, document, reader for the answer or None to let Pandoc tell, how
# the PDF is made: "docx" for a Word file, "via-docx" for others).
KNOWN = {
    "tuning": [
        ("tables", "tables.docx", None, "docx"),
        ("lists", "lists.docx", None, "docx"),
        ("headers", "headers.docx", None, "docx"),
        ("report", "report-source.md", "markdown", "via-docx"),
        ("manual", "manual.md", "markdown", "via-docx"),
        ("book", "alice.epub", None, "via-docx"),
    ],
    "held out": [
        ("block quotes", "block_quotes.docx", None, "docx"),
        ("formatting", "inline_formatting.docx", None, "docx"),
        ("numbered", "numbered_header.docx", None, "docx"),
        ("list in table", "table_with_list_cell.docx", None, "docx"),
        ("definitions", "definition_list.docx", None, "docx"),
        ("lists 2", "lists_continuing.docx", None, "docx"),
        ("one-row table", "table_one_row.docx", None, "docx"),
        ("anchors", "nested_anchors_in_header.docx", None, "docx"),
        ("rust chapter", "rust-data-types.md", "markdown", "via-docx"),
        ("gpl", "gpl-3.0.md", "markdown", "via-docx"),
    ],
}
REAL = {
    "tuning": ["attention.pdf", "bert.pdf", "p501.pdf"],
    "held out": ["nist-800-63b.pdf", "fw4.pdf", "sed.pdf", "gpt3.pdf"],
}

# "pivot" is Pivot's own converter, "pdf_oxide" the library as it comes,
# "shipped" what Pivot uses: pdf_oxide through its helper.
CONVERTERS = ["pivot", "pdf_oxide", "shipped"]
KEYS = ["words", "clean", "order", "headings", "levels", "tables"]
WORD = review.WORD


def words(text):
    return [w.lower() for w in WORD.findall(text)]


def share(want: collections.Counter, have: collections.Counter) -> float | None:
    total = sum(want.values())
    if not total:
        return None
    return 100 * sum(min(n, have[w]) for w, n in want.items()) / total


def pairs(ws):
    return collections.Counter(zip(ws, ws[1:]))


def line_key(line: str) -> str:
    return " ".join(words(line))


def running_lines(text: str) -> frozenset:
    """A real PDF's running headers and footers, from pdftotext's pages:
    lines of two words or more among the first or last three of at least
    three pages (numbers do not count, so "Chapter 3: sed scripts 15" is
    one line). They are left out of the answer and of every Markdown, so a
    converter that drops them, as a reader would want, loses nothing for it
    and one that keeps them gains nothing."""
    seen = collections.Counter()
    for page in text.split("\f"):
        lines = [line for line in page.splitlines() if line.strip()]
        edges = {line_key(line) for line in lines[:3] + lines[-3:]}
        seen.update(k for k in edges if len(k.split()) >= 2)
    return frozenset(k for k, n in seen.items() if n >= 3)


def without(text: str, running: frozenset) -> str:
    return "\n".join(line for line in text.splitlines() if line_key(line) not in running)


def norm(text: str) -> str:
    return " ".join(words(text))


class View:
    """What a document says, read from Pandoc's tree: its text in reading
    order (table cells row by row), its headings with their levels, and
    its table cells."""

    def __init__(self):
        self.text: list[str] = []
        self.headings: list[tuple[int, str]] = []
        self.cells: list[str] = []

    def inlines(self, items) -> str:
        out = []
        for i in items:
            t, c = i["t"], i.get("c")
            if t == "Str":
                out.append(c)
            elif t in ("Space", "SoftBreak", "LineBreak"):
                out.append(" ")
            elif t in ("Code", "Math"):
                out.append(c[1])
            elif t == "RawInline":
                out.append(re.sub(r"<[^>]*>", " ", c[1]))
            elif t in ("Emph", "Strong", "Strikeout", "Superscript", "Subscript", "SmallCaps",
                       "Underline"):
                out.append(self.inlines(c))
            elif t in ("Link", "Image", "Span"):
                # A link's or picture's words, never its address.
                out.append(self.inlines(c[1]))
            elif t in ("Quoted", "Cite"):
                out.append(self.inlines(c[1]))
            elif t == "Note":
                out.append(" " + self.blocks_text(c) + " ")
        return "".join(out)

    def blocks_text(self, blocks) -> str:
        inner = View()
        inner.blocks(blocks)
        return " ".join(inner.text)

    def blocks(self, blocks):
        for b in blocks:
            t, c = b["t"], b.get("c")
            if t in ("Para", "Plain"):
                self.text.append(self.inlines(c))
            elif t == "Header":
                text = self.inlines(c[2])
                self.text.append(text)
                if norm(text):
                    self.headings.append((c[0], norm(text)))
            elif t == "CodeBlock":
                self.text.append(c[1])
            elif t == "RawBlock":
                self.text.append(re.sub(r"<[^>]*>", " ", c[1]))
            elif t == "LineBlock":
                self.text += [self.inlines(line) for line in c]
            elif t in ("BlockQuote",):
                self.blocks(c)
            elif t == "Div":
                self.blocks(c[1])
            elif t == "BulletList":
                for item in c:
                    self.blocks(item)
            elif t == "OrderedList":
                for item in c[1]:
                    self.blocks(item)
            elif t == "DefinitionList":
                for term, defs in c:
                    self.text.append(self.inlines(term))
                    for d in defs:
                        self.blocks(d)
            elif t == "Figure":
                self.blocks(c[1][1])
                self.blocks(c[2])
            elif t == "Table":
                self.table(c)

    def table(self, c):
        _attr, caption, _cols, head, bodies, foot = c
        self.blocks(caption[1])
        rows = list(head[1])
        for body in bodies:
            rows += body[2] + body[3]
        rows += foot[1]
        for row in rows:
            for cell in row[1]:
                text = self.blocks_text(cell[4])
                self.text.append(text)
                if norm(text):
                    self.cells.append(norm(text))


def view(path: Path | None = None, reader: str | None = None, markdown: str | None = None) -> View:
    """Pandoc's tree of a document (`path`, read as `reader` or as Pandoc
    tells by its name) or of Markdown text (read as GitHub's Markdown)."""
    args = ["pandoc", "-t", "json"]
    if markdown is not None:
        args += ["-f", "gfm"]
        done = subprocess.run(args, input=markdown, capture_output=True, text=True, timeout=600)
    else:
        if reader:
            args += ["-f", reader]
        done = review.run(*args, str(path))
    if done.returncode != 0:
        raise RuntimeError(f"pandoc: {done.stderr.strip()[-200:]}")
    v = View()
    v.blocks(json.loads(done.stdout)["blocks"])
    return v


def pivot(op: str, source: Path, folder: Path) -> Path:
    folder.mkdir(parents=True, exist_ok=True)
    done = review.run(review.PIVOT, "run", op, str(source), "--to", str(folder), "--json")
    result = json.loads(done.stdout)
    if result.get("state") != "done":
        raise RuntimeError(f"pivot {op} {source.name}: {result.get('error')}")
    return Path(urllib.request.url2pathname(result["outputs"][0]["output"].removeprefix("file://")))


def known_pdfs(docs: dict, cases: list, made: Path) -> list:
    """(case, pdf, answer) for PDFs made from known documents."""
    out = []
    for name, doc, reader, how in cases:
        source = docs[doc]
        docx = source if how == "docx" else pivot("docx", source, made / name)
        pdf = pivot("pdf", docx, made / f"{name}-pdf")
        out.append((name, pdf, view(source, reader), True))
    return out


def convert(converter: str, pdf: Path, folder: Path) -> str:
    folder.mkdir(parents=True, exist_ok=True)
    if converter == "pivot":
        return pivot("md", pdf, folder).read_text(errors="replace")
    target = folder / f"{pdf.stem}.md"
    if converter == "shipped":
        done = review.run(HELPER, str(pdf), str(target), timeout=600)
    else:
        done = review.run(CANDIDATES, converter, str(pdf), str(target), timeout=600)
    if done.returncode != 0:
        raise RuntimeError(done.stderr.strip()[-300:])
    return target.read_text(errors="replace")


def ranks(levels: list[int]) -> dict[int, int]:
    return {level: i for i, level in enumerate(sorted(set(levels)))}


def score(answer, markdown: str, known: bool, running: frozenset = frozenset()) -> dict:
    have = view(markdown=without(markdown, running))
    a = words(" ".join(answer.text)) if known else words(answer)
    m = words(" ".join(have.text))
    row = {
        "words": share(collections.Counter(a), collections.Counter(m)),
        "clean": share(collections.Counter(m), collections.Counter(a)),
        "order": share(pairs(a), pairs(m)),
    }
    if not known:
        return row
    found = {}
    for level, text in have.headings:
        found.setdefault(text, level)
    want = answer.headings
    if want:
        row["headings"] = 100 * sum(t in found for _, t in want) / len(want)
        both = [(level, found[t]) for level, t in want if t in found]
        if both:
            ra, rm = ranks([x for x, _ in both]), ranks([y for _, y in both])
            row["levels"] = 100 * sum(ra[x] == rm[y] for x, y in both) / len(both)
    if answer.cells:
        row["tables"] = share(collections.Counter(answer.cells), collections.Counter(have.cells))
    return row


def main() -> int:
    # "pivot" is Pivot's own converter, not the pdf_oxide helper it now
    # finds beside itself.
    os.environ["PIVOT_PDF_MARKDOWN"] = "builtin"
    docs = {"report-source.md": HERE / "report-source.md"}
    for name, url, *_ in review.DOCUMENTS + EXTRA:
        docs[name] = review.fetch(name, url)
    made = OUT / "made"
    if made.exists():
        subprocess.run(["rm", "-rf", str(made)], check=True)
    sets = {}
    for group in KNOWN:
        cases = known_pdfs(docs, KNOWN[group], made)
        for name in REAL[group]:
            cases.append((Path(name).stem, docs[name], review.pdf_text(docs[name]), False))
        sets[group] = cases

    results = {}
    for cases in sets.values():
        for name, pdf, answer, known in cases:
            running = frozenset() if known else running_lines(answer)
            if running:
                answer = without(answer, running)
            for converter in CONVERTERS:
                try:
                    markdown = convert(converter, pdf, OUT / converter / name)
                    results[(name, converter)] = score(answer, markdown, known, running)
                except Exception as e:  # a failure is a result too
                    results[(name, converter)] = {"error": str(e)[:200]}
    write(sets, results)
    return 0


def cell(value):
    return "–" if value is None else f"{value:.1f}"


def write(sets, results):
    head = "| PDF | Converter | Words | Clean | Order | Headings | Levels | Tables |"
    rule = "|---|---|---|---|---|---|---|---|"
    lines = [
        "<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->",
        "<!-- SPDX-License-Identifier: GPL-3.0-or-later -->",
        "",
        "# PDF to Markdown: Pivot's converter, pdf_oxide and what Pivot ships",
        "",
        "Written by `make pdf-markdown-review` (tests/quality/pdf_markdown.py),",
        "which says how each score is measured. – means not measured (no",
        "headings or tables in the answer, or a real PDF whose structure is",
        "not known). The helper's rules were worked out on the tuning set",
        "and checked on the held-out set.",
    ]
    summary = ["", "## Averages", "", "| Set | Converter | Words | Clean | Order | Headings | Levels | Tables |",
               rule]
    for group, cases in sets.items():
        lines += ["", f"## {group.capitalize()}", "", head, rule]
        totals = {c: collections.defaultdict(list) for c in CONVERTERS}
        for name, _pdf, _answer, known in cases:
            for converter in CONVERTERS:
                r = results[(name, converter)]
                label = name + ("" if known else " (real)")
                if "error" in r:
                    lines.append(f"| {label} | {converter} | **failed**: {r['error'][:100]} | | | | | |")
                    for k in KEYS[:3]:
                        totals[converter][k].append(0.0)
                    continue
                lines.append(f"| {label} | {converter} | " + " | ".join(cell(r.get(k)) for k in KEYS) + " |")
                for k in KEYS:
                    if r.get(k) is not None:
                        totals[converter][k].append(r[k])
        for converter in CONVERTERS:
            t = totals[converter]
            avg = [sum(t[k]) / len(t[k]) if t[k] else None for k in KEYS]
            summary.append(f"| {group} | {converter} | " + " | ".join(cell(v) for v in avg) + " |")
    lines += summary
    lines += ["", "## Decision", "", DECISION.strip(), ""]
    (HERE / "pdf-markdown.md").write_text("\n".join(lines))
    print("\n".join(summary))


# Kept with the numbers it rests on; rerun the review before changing it.
DECISION = """
Pivot uses pdf_oxide, through its helper `pivot-pdf-markdown`
(crates/pivot-pdf-markdown), and keeps its own converter for when the
helper is not installed. pdf_oxide finds the headings and tables the
others miss and reads the columns of real papers and forms in order.
Its lower Clean score on the manual is its links, kept as Markdown
links. unpdf loses words on real PDFs and finds few headings.

pdf_oxide keeps a paper's numbered sections ("3.2 Attention"), set in
bold at body size, as bold text; the helper makes them headings, one
level deeper per part of the number ("shipped").
"""


if __name__ == "__main__":
    sys.exit(main())
