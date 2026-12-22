# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""The README's animated hero (P6-T29): Tidy in five seconds, from the real app.

    make readme-gif

Steward runs against the fixture home, in light and then in dark. It shows a
messy Downloads, opens the Tidy plan, runs it, and undoes it, all with its
own actions. Each step is captured as a burst of screenshots while it moves,
then held, and a short caption is set on it. Nothing is drawn by hand except
the caption, so capturing again brings it up to date.

Writes docs/screenshots/tidy-demo-light.gif and tidy-demo-dark.gif.
"""

import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tests" / "e2e"))

from gi.repository import GLib  # noqa: E402
from PIL import Image, ImageDraw, ImageFont  # noqa: E402

from harness import App, Home, Session, wait_for  # noqa: E402

OUT = REPO / "docs" / "screenshots"
SHOTS_HOME = Path(os.environ.get("SHOTS_HOME", "/home/alex"))
WIDTH = 960  # GitHub shows a README at most about 900 px wide

# Each step: caption, how long the last frame is held (ms).
STEPS = [
    ("A messy Downloads", 1400),
    ("Tidy shows the plan first", 2200),
    ("One click: sorted into folders", 2000),
    ("Ctrl+Z: everything is back", 1600),
]


def s(text: str) -> GLib.Variant:
    return GLib.Variant("s", text)


def dialog(app):
    return (app.state()["active_window"]["dialog"] or {}).get("type")


def burst(app, folder: Path, name: str, seconds: float = 0.9) -> list[Path]:
    """Screenshots as fast as the app gives them, while a step moves."""
    shots, end, n = [], time.monotonic() + seconds, 0
    while time.monotonic() < end:
        shots.append(app.screenshot(folder / f"{name}-{n:02d}.png"))
        n += 1
    app.wait_idle()
    shots.append(app.screenshot(folder / f"{name}-{n:02d}.png"))
    return shots


def caption(im: Image.Image, text: str, dark: bool) -> Image.Image:
    """A small pill in the bottom-left corner, in the icon's aubergine."""
    im = im.convert("RGB")
    d = ImageDraw.Draw(im)
    size = max(18, im.width // 52)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/ubuntu/Ubuntu-M.ttf", size)
    except OSError:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", size)
    box = d.textbbox((0, 0), text, font=font)
    w, h = box[2] - box[0], box[3] - box[1]
    pad, margin = size // 2, size
    x, y = margin, im.height - margin - h - 2 * pad
    d.rounded_rectangle([x, y, x + w + 3 * pad, y + h + 2 * pad], radius=(h + 2 * pad) // 2,
                        fill=(180, 90, 169) if dark else (119, 33, 111))
    d.text((x + 1.5 * pad, y + pad - box[1]), text, font=font, fill=(255, 255, 255))
    return im


def gif(steps: list[tuple[str, int, list[Path]]], dest: Path, dark: bool) -> None:
    frames, durations = [], []
    for text, hold, shots in steps:
        # Drop repeats: a frame identical to the one before only adds bytes.
        last = None
        for i, shot in enumerate(shots):
            im = Image.open(shot).convert("RGB")
            if last is not None and im.tobytes() == last.tobytes() and i < len(shots) - 1:
                continue
            last = im
            scaled = im.resize((WIDTH, round(im.height * WIDTH / im.width)), Image.LANCZOS)
            frames.append(caption(scaled, text, dark))
            durations.append(90)
        durations[-1] = hold
    # One shared palette keeps colours steady from frame to frame.
    palette = frames[len(frames) // 2].quantize(colors=255, method=Image.Quantize.MEDIANCUT)
    paletted = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    paletted[0].save(dest, save_all=True, append_images=paletted[1:], duration=durations,
                     loop=0, optimize=True, disposal=1)
    print(f"wrote {dest} ({len(frames)} frames, {dest.stat().st_size // 1024} KB)", flush=True)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        root = Path(tmp)
        source = SHOTS_HOME if SHOTS_HOME.is_dir() and os.access(SHOTS_HOME, os.W_OK) else root / "home"
        subprocess.run(["find", str(source), "-mindepth", "1", "-delete"], check=False)
        subprocess.run([sys.executable, "-I", str(REPO / "docker/scripts/make-fixture-home"), str(source),
                        "--force"], check=True, capture_output=True)
        home = Home(source)
        session = Session(root / "session", home.path)
        session.start()
        try:
            # Each theme from a fresh start, so nothing from the last run
            # (a message, a selection) shows in the first frame.
            for theme in ("light", "dark"):
                dark = theme == "dark"
                app = App(session, home, extra_env={"STEWARD_FAKE_NOW": home.manifest["now"],
                                                    "STEWARD_NO_WELCOME": "1", "STEWARD_TEST_NO_CLOUD": "1"})
                try:
                    app.launch()
                    app.dismiss_welcome()
                    app.wait_index_idle(60)
                    app.action("app.color-scheme", s(theme))
                    wait_for(lambda: app.state()["dark"] == dark, f"the {theme} style", 5)
                    shots = root / theme
                    app.open_folder(home / "Downloads")
                    app.wait_idle()
                    taken = [burst(app, shots, "1-messy", 0.2)]
                    app.action("win.tidy-downloads")
                    wait_for(lambda: dialog(app) == "tidy", "the Tidy plan", 10)
                    taken.append(burst(app, shots, "2-plan"))
                    app.action("win.tidy-run", GLib.Variant("s", ""))
                    wait_for(lambda: dialog(app) is None, "the plan to close", 10)
                    taken.append(burst(app, shots, "3-tidy", 1.2))
                    app.action("win.undo")
                    taken.append(burst(app, shots, "4-undo", 1.2))
                    gif([(text, hold, frames) for (text, hold), frames in zip(STEPS, taken)],
                        OUT / f"tidy-demo-{theme}.gif", dark)
                finally:
                    app.stop()
        finally:
            session.stop()


if __name__ == "__main__":
    main()
