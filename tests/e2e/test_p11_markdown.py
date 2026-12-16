# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: the Markdown preview reads documents as GitHub does (P11-T18).

comrak parses (CommonMark and GitHub Flavored Markdown with alerts,
footnotes, math, front matter and emoji), syntect colours code, ammonia
sanitizes, and Qt's rich text draws it in the window's colours.
"""

from gi.repository import GLib

from harness.wait import wait_for

DOC = """---
title: Release notes
version: 1.3
---

# Steward notes

> [!TIP]
> Press Ctrl+K to find anything.

| Key | Does |
|:----|-----:|
| F3  | Two panes |

- [x] Menus
- [ ] Markdown

See the footnote[^one] and [the end](#the-end). :sparkles:

```rust
fn main() { println!("hi"); }
```

```mermaid
graph TD; A-->B
```

<script>document.title = "x"</script>
<iframe src="https://example.invalid/"></iframe>

## The end

Done.

[^one]: A footnote.
"""


def md(app) -> dict:
    return app.state()["markdown"]


def test_E11_17_github_markdown_in_the_preview(app, home):
    folder = home / "Documents" / "Notes"
    folder.mkdir(exist_ok=True)
    doc = folder / "notes.md"
    doc.write_text(DOC)
    app.open_folder(folder)
    app.select("notes.md")
    app.press("return")
    wait_for(lambda: app.state()["tools"]["page"] == "markdown", "the Markdown page")
    state = wait_for(lambda: (m := md(app)) and m.get("preview") and m, "the preview")
    html = state["preview"]
    # Front matter becomes a small table, not text with dashes.
    assert "Release notes" in html and "title: Release notes" not in html
    # An alert, a table with its alignment, task items, a footnote, emoji.
    for want in ("Tip", "Press Ctrl+K", "<th", 'align="right"', "☑", "☐", "fn-one", "A footnote", "✨"):
        assert want in html, f"{want!r} not in the preview"
    # Code blocks keep their text for Copy, with colours for Rust.
    assert state["codes"] == ['fn main() { println!("hi"); }', "graph TD; A-->B"]
    assert "copy:0" in html and "copy:1" in html and "<span style=" in html
    # Headings and footnotes have anchors, GitHub's names.
    assert state["anchors"] == ["steward-notes", "fnref-one", "the-end", "fn-one"]
    # Nothing that runs or fetches survives.
    assert "script" not in html and "iframe" not in html and "example.invalid" not in html
    # Copy puts the code on the clipboard and says so.
    app.action("win.md-link", GLib.Variant("s", "copy:0"))
    wait_for(lambda: app.state()["last_toast"] == "Copied", "the Copied toast")
