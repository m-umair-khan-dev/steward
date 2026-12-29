# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""P6's quality review: Pivot's document and PDF work on a fixed set of real
documents, with the results written to tests/quality/results.md.

The documents are downloaded (never kept in the repository), each from a
fixed commit or a fixed version, and checked against its SHA-256. Each case
runs `pivot run` as a person would, then measures what can be measured:

- text kept: the share of the source's words (three letters or more,
  counted with repeats) found in the result, read back by a different
  program than the one that wrote it;
- pages: a PDF's page count against the source's pages or slides;
- size and time.

What numbers cannot say (layout, tables, pictures) is looked at by a person:
every result is left in the output folder, and a picture of each PDF
result's first page is made beside it.

Run it with `make quality` (in Docker, with the engines).
"""

import collections
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import urllib.request
import zipfile
from html.parser import HTMLParser
from pathlib import Path

HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get("PIVOT_QUALITY_CACHE", "/var/cache/cargo-target/quality/documents"))
OUT = Path(os.environ.get("PIVOT_QUALITY_OUT", "/var/cache/cargo-target/quality/results"))
PIVOT = os.environ.get("PIVOT", "/var/cache/cargo-target/debug/pivot")

PANDOC = "https://raw.githubusercontent.com/jgm/pandoc/b3785f57025fee0f9e8ac679dbdd5f99373bd239"
POI = "https://raw.githubusercontent.com/apache/poi/7b4112e1e35af42d24374154c54f75b0ecc9bf32/test-data"

# name, URL, where it comes from and its licence, what it tests.
DOCUMENTS = [
    ("attention.pdf", "https://arxiv.org/pdf/1706.03762v7",
     "arXiv 1706.03762v7, a research paper typeset with LaTeX",
     "headings, equations, tables, figures, references"),
    ("lists.docx", f"{PANDOC}/test/docx/lists.docx",
     "Pandoc's test files (GPL-2.0-or-later)", "nested and numbered lists"),
    ("tables.docx", f"{PANDOC}/test/docx/tables.docx",
     "Pandoc's test files (GPL-2.0-or-later)", "tables"),
    ("headers.docx", f"{PANDOC}/test/docx/headers.docx",
     "Pandoc's test files (GPL-2.0-or-later)", "heading levels"),
    ("manual.md", f"{PANDOC}/MANUAL.txt",
     "Pandoc's manual, Markdown (GPL-2.0-or-later)", "a long Markdown document"),
    ("sample.doc", f"{POI}/document/SampleDoc.doc",
     "Apache POI test data (Apache-2.0)", "an old Word file"),
    ("sample.xlsx", f"{POI}/spreadsheet/SampleSS.xlsx",
     "Apache POI test data (Apache-2.0)", "a spreadsheet"),
    ("sample.xls", f"{POI}/spreadsheet/SampleSS.xls",
     "Apache POI test data (Apache-2.0)", "an old Excel file"),
    ("sample.pptx", f"{POI}/slideshow/sample.pptx",
     "Apache POI test data (Apache-2.0)", "slides"),
    ("sample.ppt", f"{POI}/slideshow/SampleShow.ppt",
     "Apache POI test data (Apache-2.0)", "old PowerPoint slides"),
    ("alice.epub", "https://www.gutenberg.org/ebooks/11.epub3.images",
     "Project Gutenberg #11, public domain in the USA", "a whole book with pictures"),
]

# document, operation, options. The text kept is measured against the
# source's own text.
CASES = [
    ("attention.pdf", "txt", {}),
    ("attention.pdf", "md", {}),
    ("attention.pdf", "docx", {}),
    ("attention.pdf", "odt", {}),
    ("attention.pdf", "epub", {}),
    ("attention.pdf", "html", {}),
    ("attention.pdf", "tool:compress", {}),
    ("attention.pdf", "tool:archive-pdf", {}),
    ("attention.pdf", "tool:split-pdf", {}),
    ("attention.pdf", "tool:organize-pdf", {"order": "3, 1:90, 2"}),
    ("lists.docx", "pdf", {}),
    ("lists.docx", "md", {}),
    ("lists.docx", "odt", {}),
    ("tables.docx", "pdf", {}),
    ("tables.docx", "md", {}),
    ("tables.docx", "html", {}),
    ("headers.docx", "md", {}),
    ("headers.docx", "epub", {}),
    ("manual.md", "docx", {}),
    ("manual.md", "html", {}),
    ("manual.md", "epub", {}),
    ("manual.md", "odt", {}),
    ("sample.doc", "pdf", {}),
    ("sample.doc", "docx", {}),
    ("sample.doc", "txt", {}),
    ("sample.xlsx", "csv", {}),
    ("sample.xlsx", "ods", {}),
    ("sample.xlsx", "pdf", {}),
    ("sample.xls", "pdf", {}),
    ("sample.xls", "xlsx", {}),
    ("sample.xls", "csv", {}),
    ("sample.pptx", "pdf", {}),
    ("sample.pptx", "odp", {}),
    ("sample.ppt", "pdf", {}),
    ("sample.ppt", "pptx", {}),
    ("alice.epub", "docx", {}),
    ("alice.epub", "md", {}),
    ("alice.epub", "html", {}),
    ("alice.epub", "txt", {}),
]

WORD = re.compile(r"[^\W\d_]{3,}")


def words(text: str) -> collections.Counter:
    return collections.Counter(w.lower() for w in WORD.findall(text))


def kept(source: collections.Counter, result: collections.Counter) -> float | None:
    total = sum(source.values())
    if total == 0:
        return None
    return sum(min(n, result[w]) for w, n in source.items()) / total


class _Text(HTMLParser):
    def __init__(self):
        super().__init__()
        self.parts, self.skip = [], 0

    def handle_starttag(self, tag, attrs):
        if tag in ("script", "style"):
            self.skip += 1

    def handle_endtag(self, tag):
        if tag in ("script", "style") and self.skip:
            self.skip -= 1
        if tag in ("p", "div", "br", "li", "tr", "h1", "h2", "h3", "h4", "td", "th"):
            self.parts.append("\n")

    def handle_data(self, data):
        if not self.skip:
            self.parts.append(data)


def html_text(markup: str) -> str:
    p = _Text()
    p.feed(markup)
    return " ".join(p.parts)


# Where a word ends in office XML: paragraphs, cells, tabs, breaks and
# spaces. Other tags vanish, since Word splits one word into runs ("Sim",
# "ple") when its formatting history changes mid-word.
BREAKS = re.compile(r"</(w:p|w:tc|a:p|text:p|text:h|table:table-cell|si|c)>"
                    r"|<(w:tab|w:br|w:cr|text:s|text:tab|text:line-break)\b[^>]*/?>")


def xml_text(markup: str) -> str:
    """Text of an XML part, words kept whole across formatting runs."""
    return re.sub(r"<[^>]+>", "", BREAKS.sub(" ", markup))


def run(*args, timeout=600) -> subprocess.CompletedProcess:
    return subprocess.run(args, capture_output=True, text=True, timeout=timeout)


def pdf_text(path: Path) -> str:
    return run("pdftotext", "-enc", "UTF-8", str(path), "-").stdout


def pdf_pages(path: Path) -> int | None:
    info = run("pdfinfo", str(path)).stdout
    m = re.search(r"^Pages:\s+(\d+)", info, re.M)
    return int(m.group(1)) if m else None


def zip_text(path: Path, parts: re.Pattern) -> str:
    with zipfile.ZipFile(path) as z:
        # A cell's formula (<f>SUM(A7:C7)</f>) is not its text; its value is.
        return " ".join(xml_text(re.sub(r"<f\b[^>]*>[^<]*</f>", "", z.read(n).decode("utf-8", "replace")))
                        for n in sorted(z.namelist()) if parts.search(n))


def text_of(path: Path) -> str:
    """A file's words, read by a program other than the one that wrote it
    where possible: Poppler for PDF, the XML inside a zip for office files
    and EPUB, Python's HTML parser for HTML."""
    ext = path.suffix.lower()
    if path.is_dir():
        return " ".join(text_of(p) for p in sorted(path.iterdir()))
    if ext == ".pdf":
        return pdf_text(path)
    if ext == ".docx":
        return zip_text(path, re.compile(r"^word/(document|footnotes|endnotes)\.xml$"))
    if ext in (".odt", ".ods", ".odp"):
        return zip_text(path, re.compile(r"^content\.xml$"))
    if ext == ".pptx":
        return zip_text(path, re.compile(r"^ppt/slides/slide\d+\.xml$"))
    if ext == ".xlsx":
        return zip_text(path, re.compile(r"^xl/(sharedStrings|worksheets/sheet\d+)\.xml$"))
    if ext == ".epub":
        with zipfile.ZipFile(path) as z:
            return " ".join(html_text(z.read(n).decode("utf-8", "replace"))
                            for n in sorted(z.namelist())
                            if n.endswith((".xhtml", ".html", ".htm")))
    if ext in (".html", ".htm"):
        return html_text(path.read_text(errors="replace"))
    return path.read_text(errors="replace")


def fetch(name: str, url: str) -> Path:
    path = CACHE / name
    if not path.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        req = urllib.request.Request(url, headers={"User-Agent": "pivot-quality-review"})
        with urllib.request.urlopen(req, timeout=120) as r:
            data = r.read()
        path.write_bytes(data)
    return path


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def first_page_picture(pdf: Path) -> None:
    run("pdftoppm", "-f", "1", "-l", "1", "-scale-to", "900", "-png", "-singlefile",
        str(pdf), str(pdf.with_suffix("")) + ".page1")


def source_pages(doc: Path, reference_pdf: dict) -> int | None:
    if doc.suffix == ".pdf":
        return pdf_pages(doc)
    made = reference_pdf.get(doc.name)
    return pdf_pages(made) if made else None


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    known = json.loads((HERE / "documents.json").read_text()) if (HERE / "documents.json").exists() else {}
    docs, sums, notes = {}, {}, []
    for name, url, origin, tests in DOCUMENTS:
        path = fetch(name, url)
        sums[name] = sha256(path)
        if name in known and known[name] != sums[name]:
            notes.append(f"{name} has changed at its source since the set was fixed "
                         f"(was {known[name][:12]}, now {sums[name][:12]}).")
        docs[name] = path
    (HERE / "documents.json").write_text(json.dumps(sums, indent=2, sort_keys=True) + "\n")

    # The source's own words: a PDF by Poppler; a Word or OpenDocument file,
    # slides and sheets by their XML; old Office files through Pivot's PDF
    # of them (so their figure says only that the other results agree).
    reference_pdf = {}
    rows = []
    for name, op, options in CASES:
        doc = docs[name]
        work = OUT / f"{doc.name.replace('.', '-')}-{op.replace(':', '-')}"
        if work.exists():
            subprocess.run(["rm", "-rf", str(work)], check=True)
        work.mkdir(parents=True)
        args = [PIVOT, "run", op, str(doc), "--to", str(work), "--json"]
        for k, v in options.items():
            args += ["--set", f"{k}={v}"]
        started = time.monotonic()
        done = run(*args, timeout=900)
        took = time.monotonic() - started
        try:
            result = json.loads(done.stdout)
        except json.JSONDecodeError:
            result = {"state": "failed", "error": {"message": (done.stderr or done.stdout)[-300:]}}
        row = {"doc": name, "op": op, "options": options, "seconds": round(took, 1),
               "state": result.get("state")}
        if result.get("state") != "done":
            row["error"] = (result.get("error") or {}).get("message", "")
            rows.append(row)
            continue
        made = [Path(urllib.request.url2pathname(o["output"].removeprefix("file://")))
                for o in result.get("outputs", [])]
        row["bytes"] = sum(p.stat().st_size if p.is_file() else
                           sum(q.stat().st_size for q in p.rglob("*") if q.is_file())
                           for p in made)
        row["source_bytes"] = doc.stat().st_size
        if op == "pdf" and made:
            reference_pdf[name] = made[0]
        out_text = " ".join(text_of(p) for p in made)
        row["out_words"] = sum(words(out_text).values())
        pdfs = [p for p in made if p.suffix == ".pdf"] + \
               [q for p in made if p.is_dir() for q in sorted(p.glob("*.pdf"))]
        if pdfs:
            row["pages"] = sum(pdf_pages(p) or 0 for p in pdfs)
            row["source_pages"] = source_pages(doc, reference_pdf)
            first_page_picture(pdfs[0])
        rows.append((row, doc, out_text))

    # Text kept, now the old Office files have their PDF.
    final = []
    for item in rows:
        if isinstance(item, dict):
            final.append(item)
            continue
        row, doc, out_text = item
        if doc.suffix in (".doc", ".xls", ".ppt"):
            ref = reference_pdf.get(doc.name)
            source = text_of(ref) if ref else ""
            row["reference"] = "Pivot's PDF of it"
        elif doc.suffix == ".md":
            # Markdown as read, not its markup (link addresses, code fences).
            source = run("pandoc", "-f", "markdown", "-t", "plain", str(doc)).stdout
            row["reference"] = "the source"
        else:
            source = text_of(doc)
            row["reference"] = "the source"
        k = kept(words(source), words(out_text))
        if row["op"] == "tool:organize-pdf":
            # Three pages of the source are asked for, not all.
            k = None
        row["kept"] = None if k is None else round(k * 100, 1)
        final.append(row)

    (OUT / "results.json").write_text(json.dumps(final, indent=2) + "\n")
    write_report(final, notes)
    failed = [r for r in final if r["state"] != "done"]
    print(f"{len(final) - len(failed)} of {len(final)} done; report in {HERE / 'results.md'}")
    return 1 if failed else 0


def write_report(rows, notes):
    lines = [
        "<!-- SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com> -->",
        "<!-- SPDX-License-Identifier: GPL-3.0-or-later -->",
        "",
        "# P6 quality review: numbers",
        "",
        "Written by `make quality` (tests/quality/review.py). The documents are",
        "listed in review.py with where each comes from; their SHA-256 sums are",
        "in documents.json. **Text kept** is the share of the source's words",
        "found in the result, read back by another program. The person's",
        "review of layout, tables and pictures is in [review.md](review.md).",
        "",
    ]
    for n in notes:
        lines.append(f"> {n}")
    if notes:
        lines.append("")
    lines += ["| Document | Made | Text kept | Pages | Size | Time |",
              "|---|---|---|---|---|---|"]
    for r in rows:
        made = r["op"] + ("" if not r["options"] else
                          " (" + ", ".join(f"{k}={v}" for k, v in r["options"].items()) + ")")
        if r["state"] != "done":
            lines.append(f"| {r['doc']} | {made} | **failed**: {r.get('error', '')[:120]} | | | {r['seconds']} s |")
            continue
        kept_ = "" if r.get("kept") is None else f"{r['kept']}%"
        if kept_ and r.get("reference") != "the source":
            kept_ += " ¹"
        pages = ""
        if "pages" in r:
            pages = f"{r['pages']}" + (f" of {r['source_pages']}" if r.get("source_pages") else "")
        size = f"{r['bytes'] / 1024:.0f} KB from {r['source_bytes'] / 1024:.0f} KB"
        lines.append(f"| {r['doc']} | {made} | {kept_} | {pages} | {size} | {r['seconds']} s |")
    lines += ["", "¹ Measured against Pivot's own PDF of the old Office file, so it says the",
              "results agree with each other, not that nothing was lost.", ""]
    (HERE / "results.md").write_text("\n".join(lines))


if __name__ == "__main__":
    sys.exit(main())
