# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""E14-26: a thumbnail that failed is tried again once the file changes
(P14-T41)."""

import io

from PIL import Image


def test_E14_26_a_file_finished_after_a_failed_thumbnail_gets_one(app, home):
    """P14-T41: a recording shows in its folder while it is written, and an
    MP4 cannot be read until it ends. Its thumbnail failed then, and was
    never tried again in that session. A failure now counts for that version
    of the file: once the file is finished, the thumbnail comes."""
    folder = home / "Videos" / "e1426"
    folder.mkdir(parents=True)
    out = io.BytesIO()
    Image.linear_gradient("L").resize((320, 200)).convert("RGB").save(out, "PNG")
    picture = out.getvalue()
    clip = folder / "recording.png"
    clip.write_bytes(picture[:60])
    app.open_folder(folder)
    app.wait_for(lambda: app.state()["folder"]["thumbs_failed"] >= 1, "the half-written file to fail",
                 timeout=30)
    assert not app.folder()["cards"][0]["thumbnail"]

    # Finished, the way a recorder finishes: the same file, written to the end.
    with clip.open("r+b") as f:
        f.seek(60)
        f.write(picture[60:])
    app.wait_for(lambda: (cards := app.folder()["cards"]) and cards[0]["thumbnail"],
                 "the thumbnail of the finished file", timeout=30)


def test_E14_57_pdfs_and_videos_get_a_page_and_a_frame(app, home):
    """P14-T80: Steward thumbnails any type the system has a thumbnailer
    for. Ubuntu's AppArmor profiles let the PDF thumbnailers (Papers,
    Evince) read and write only /tmp/gnome-desktop-* names, and Steward's
    sandbox used others, so every PDF was refused. The fixture's PDFs and
    videos are real ones, and the dev image has both thumbnailers."""
    app.open_folder(home / "Downloads")

    def card(name):
        return next((c for c in app.folder()["cards"] if c["name"] == name), None)

    for name in ("Boarding-pass.pdf", "Invoice-0923.pdf", "team-offsite.mp4"):
        app.select(name)  # brings the card on screen, where thumbnails are made
        app.wait_for(lambda name=name: (c := card(name)) and c["thumbnail"], f"the thumbnail of {name}",
                     timeout=30)
