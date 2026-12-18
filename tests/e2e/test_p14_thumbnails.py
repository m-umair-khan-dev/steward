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
