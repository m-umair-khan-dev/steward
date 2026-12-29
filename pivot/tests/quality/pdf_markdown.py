# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PDF to Markdown, compared: Pivot's own converter (Poppler's pdftohtml and
pdf_markdown.rs) against the Rust libraries pdf_oxide and unpdf, on PDFs
whose right answer is known and on real ones.

PDFs with a known answer are made here by LibreOffice (through Pivot) from
documents whose text, headings and tables are known: Pandoc's Word test
files, the Pandoc manual, a whole book and a report written for this
(report-source.md). Real PDFs (a LaTeX paper, a two-column conference
paper, a tax publication full of tables) have no answer but their own text,
read by pdftotext.

Scores, each from 0 to 100:

- words: the answer's words found in the Markdown (with repeats);
- clean: the Markdown's words found in the answer (junk lowers it);
- order: the answer's pairs of neighbouring words found as neighbours in
  the Markdown, which falls when lines, columns or pages come out mixed;
- headings: the answer's headings found as Markdown headings (known
  answers only);
- tables: the answer's table cells found as cells of Markdown tables
  (known answers with tables only).

Run with `make pdf-markdown-review` (in Docker; the candidates are built
from spikes/pdf-markdown-candidates). Writes pdf-markdown.md beside this.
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

# More real PDFs, beside the paper in review.DOCUMENTS.
EXTRA = [
    ("bert.pdf", "https://aclanthology.org/N19-1423.pdf",
     "ACL Anthology N19-1423 (CC BY 4.0), two columns with tables"),
    ("p501.pdf", "https://www.irs.gov/pub/irs-pdf/p501.pdf",
     "IRS Publication 501 (US government, public domain), many tables"),
]

# "pivot" is Pivot's own converter; "shipped" is what Pivot uses when its
# helper is installed: pdf_oxide and the helper's numbered headings.
CONVERTERS = ["pivot", "pdf_oxide", "unpdf", "shipped"]
HELPER = "/var/cache/cargo-target/debug/pivot-pdf-markdown"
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


def norm(cell: str) -> str:
    cell = re.sub(r"[*_`\\]", "", cell)
    return " ".join(cell.split()).lower()


def headings(markdown: str) -> list[str]:
    found = []
    for line in markdown.splitlines():
        m = re.match(r"^\s{0,3}#{1,6}\s+(.*?)\s*#*\s*$", line)
        if m and m.group(1).strip():
            found.append(norm(m.group(1)))
    return found


def table_cells(markdown: str) -> list[str]:
    """Cells of pipe tables (separator rows left out)."""
    cells = []
    for line in markdown.splitlines():
        s = line.strip()
        if s.startswith("|") and s.count("|") >= 2:
            parts = [p for p in s.strip("|").split("|")]
            if all(re.fullmatch(r"\s*:?-{2,}:?\s*", p) for p in parts):
                continue
            cells += [norm(p) for p in parts if norm(p)]
    return cells


def pandoc_markdown(path: Path, reader: str | None = None, to: str = "gfm") -> str:
    args = ["pandoc", str(path), "-t", to, "--wrap=none"]
    if reader:
        args[1:1] = ["-f", reader]
    return review.run(*args).stdout


def pivot(op: str, source: Path, folder: Path) -> Path:
    folder.mkdir(parents=True, exist_ok=True)
    done = review.run(review.PIVOT, "run", op, str(source), "--to", str(folder), "--json")
    result = json.loads(done.stdout)
    if result.get("state") != "done":
        raise RuntimeError(f"pivot {op} {source.name}: {result.get('error')}")
    return Path(urllib.request.url2pathname(result["outputs"][0]["output"].removeprefix("file://")))


def known_pdfs(docs: dict) -> list:
    """(name, pdf, answer markdown) for PDFs made from known documents."""
    made = OUT / "made"
    if made.exists():
        subprocess.run(["rm", "-rf", str(made)], check=True)
    report_md = HERE / "report-source.md"
    report_docx = pivot("docx", report_md, made / "report")
    manual_docx = pivot("docx", docs["manual.md"], made / "manual")
    book_docx = pivot("docx", docs["alice.epub"], made / "book")
    # The answer as Markdown (for its headings and tables) and as plain
    # text (for its words and their order: no link addresses or markup).
    cases = [
        ("tables", docs["tables.docx"], docs["tables.docx"], None),
        ("lists", docs["lists.docx"], docs["lists.docx"], None),
        ("headers", docs["headers.docx"], docs["headers.docx"], None),
        ("report", report_docx, report_md, "markdown"),
        ("manual", manual_docx, docs["manual.md"], "markdown"),
        ("book", book_docx, docs["alice.epub"], None),
    ]
    out = []
    for name, docx, source, reader in cases:
        pdf = pivot("pdf", docx, made / f"{name}-pdf")
        answer = (pandoc_markdown(source, reader), pandoc_markdown(source, reader, "plain"))
        out.append((name, pdf, answer, True))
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


def score(answer: tuple[str, str], markdown: str, known: bool) -> dict:
    answer_md, answer_text = answer
    a, m = words(answer_text), words(markdown)
    row = {
        "words": share(collections.Counter(a), collections.Counter(m)),
        "clean": share(collections.Counter(m), collections.Counter(a)),
        "order": share(pairs(a), pairs(m)),
    }
    if known:
        want = headings(answer_md)
        have = set(headings(markdown))
        row["headings"] = 100 * sum(h in have for h in want) / len(want) if want else None
        want_cells = table_cells(answer_md)
        have_cells = collections.Counter(table_cells(markdown))
        row["tables"] = share(collections.Counter(want_cells), have_cells) if want_cells else None
    return row


def main() -> int:
    # "pivot" is Pivot's own converter, not the pdf_oxide helper it now
    # finds beside itself.
    os.environ["PIVOT_PDF_MARKDOWN"] = "builtin"
    docs = {}
    for name, url, *_ in review.DOCUMENTS + [(n, u, o, "") for n, u, o in EXTRA]:
        docs[name] = review.fetch(name, url)
    cases = known_pdfs(docs)
    for name in ("attention.pdf", "bert.pdf", "p501.pdf"):
        text = review.pdf_text(docs[name])
        cases.append((Path(name).stem, docs[name], (text, text), False))

    results = {}
    for name, pdf, answer, known in cases:
        for converter in CONVERTERS:
            try:
                markdown = convert(converter, pdf, OUT / converter / name)
                results[(name, converter)] = score(answer, markdown, known)
            except Exception as e:  # a failure is a result too
                results[(name, converter)] = {"error": str(e)[:200]}
    write(cases, results)
    return 0


def cell(value):
    return "–" if value is None else f"{value:.1f}"


def write(cases, results):
    keys = ["words", "clean", "order", "headings", "tables"]
    lines = [
        "<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->",
        "<!-- SPDX-License-Identifier: GPL-3.0-or-later -->",
        "",
        "# PDF to Markdown: Pivot's converter, pdf_oxide and unpdf",
        "",
        "Written by `make pdf-markdown-review` (tests/quality/pdf_markdown.py),",
        "which says how each score is measured. – means not measured (no",
        "headings or tables in the answer, or a real PDF whose structure is",
        "not known).",
        "",
        "| PDF | Converter | Words | Clean | Order | Headings | Tables |",
        "|---|---|---|---|---|---|---|",
    ]
    totals = {c: collections.defaultdict(list) for c in CONVERTERS}
    for name, _pdf, _answer, known in cases:
        for converter in CONVERTERS:
            r = results[(name, converter)]
            label = name + ("" if known else " (real)")
            if "error" in r:
                lines.append(f"| {label} | {converter} | **failed**: {r['error'][:100]} | | | | |")
                for k in keys[:3]:
                    totals[converter][k].append(0.0)
                continue
            lines.append(f"| {label} | {converter} | " + " | ".join(cell(r.get(k)) for k in keys) + " |")
            for k in keys:
                if r.get(k) is not None:
                    totals[converter][k].append(r[k])
    lines += ["", "## Averages", "", "| Converter | Words | Clean | Order | Headings | Tables |",
              "|---|---|---|---|---|---|"]
    for converter in CONVERTERS:
        t = totals[converter]
        avg = [sum(t[k]) / len(t[k]) if t[k] else None for k in keys]
        lines.append(f"| {converter} | " + " | ".join(cell(v) for v in avg) + " |")
    lines += ["", "## Decision", "", DECISION.strip(), ""]
    (HERE / "pdf-markdown.md").write_text("\n".join(lines))
    print("\n".join(lines[-6:]))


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
