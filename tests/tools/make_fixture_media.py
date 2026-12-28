#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes the pictures, videos and screenshots in the fixture home.

The fixture home is what every screenshot, the site's demo and the tests
show. Its photos and videos are illustrations drawn here, in Steward's own
colours (aubergine, warm cream, apricot, a little teal) and in layers, like
the app's icon; its screenshots are Steward's own. The results are committed
under tests/fixtures/media/ and make-fixture-home only copies them.

    python3 tests/tools/make_fixture_media.py

Needs Pillow (with libimagequant) and ffmpeg (libx264, libvpx-vp9). Every
scene is drawn from fixed numbers, so a run makes the same pictures.
"""

from __future__ import annotations

import math
import random
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

REPO = Path(__file__).resolve().parents[2]
OUT = REPO / "tests" / "fixtures" / "media"
SHOTS = REPO / "docs" / "screenshots"

# Steward's colours (Theme.qml's Aubergine on warm cream), plus a few between.
DEEP = (58, 16, 46)
AUBERGINE = (119, 41, 83)
PLUM = (170, 84, 112)
ROSE = (214, 128, 120)
APRICOT = (244, 170, 120)
SAND = (236, 190, 140)
SUN = (255, 214, 140)
CREAM = (253, 236, 214)
LILAC = (222, 190, 214)
MAUVE = (150, 96, 140)
TEAL = (32, 160, 150)
TEAL_DARK = (16, 94, 112)
TEAL_LIGHT = (150, 214, 200)
MINT = (80, 220, 180)
SS = 2  # drawn at twice the size, then scaled down: smooth edges


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


class Canvas:
    """A scene in progress. Coordinates are fractions of the width and
    height, so a scene draws the same at any size."""

    def __init__(self, w: int, h: int):
        self.w, self.h = w * SS, h * SS
        self.size = (w, h)
        self.im = Image.new("RGB", (self.w, self.h), CREAM)
        self.d = ImageDraw.Draw(self.im)

    def x(self, f):
        return f * self.w

    def y(self, f):
        return f * self.h

    def gradient(self, top, bottom, y0=0.0, y1=1.0, *stops):
        """A vertical gradient from y0 to y1, through optional (t, colour) stops."""
        points = [(0.0, top), *stops, (1.0, bottom)]
        a, b = int(self.y(y0)), int(self.y(y1))
        for py in range(a, b):
            t = (py - a) / max(1, b - a)
            for (t0, c0), (t1, c1) in zip(points, points[1:]):
                if t0 <= t <= t1:
                    self.d.line([(0, py), (self.w, py)], fill=mix(c0, c1, (t - t0) / max(1e-6, t1 - t0)))
                    break

    def ridge(self, base, amp, freq, phase, colour, sharp=0.0):
        """Rolling hills: a sum of waves, filled down to the bottom edge.
        `sharp` folds the wave into peaked dunes."""
        pts = [(0, self.h)]
        for px in range(0, self.w + 8, 8):
            u = px / self.w
            wave = math.sin(u * freq * math.tau + phase) + 0.4 * math.sin(u * freq * 2.7 * math.tau + phase * 2)
            if sharp:
                wave = (1 - sharp) * wave + sharp * (1 - 2 * abs(math.sin(u * freq * math.pi + phase)))
            pts.append((px, self.y(base) + self.y(amp) * wave))
        pts.append((self.w, self.h))
        self.d.polygon(pts, fill=colour)

    def disc(self, cx, cy, r, colour):
        r *= self.h
        self.d.ellipse((self.x(cx) - r, self.y(cy) - r, self.x(cx) + r, self.y(cy) + r), fill=colour)

    def glow(self, cx, cy, r, colour, strength=1.0):
        layer = Image.new("L", (self.w, self.h), 0)
        rr = r * self.h
        ImageDraw.Draw(layer).ellipse((self.x(cx) - rr, self.y(cy) - rr, self.x(cx) + rr, self.y(cy) + rr),
                                      fill=round(255 * strength))
        layer = layer.filter(ImageFilter.GaussianBlur(rr * 0.6))
        self.im.paste(Image.new("RGB", (self.w, self.h), colour), (0, 0), layer)

    def stars(self, n, seed, ymax, colour=CREAM):
        rnd = random.Random(seed)
        for _ in range(n):
            px, py, r = rnd.random() * self.w, rnd.random() * self.y(ymax), rnd.choice((1.5, 2, 2, 3)) * SS
            self.d.ellipse((px - r, py - r, px + r, py + r), fill=colour)

    def cloud(self, cx, cy, s, colour):
        for dx, dy, r in ((-0.9, 0.15, 0.55), (-0.3, -0.2, 0.75), (0.4, -0.05, 0.65), (0.95, 0.2, 0.45)):
            self.disc(cx + dx * s * self.h / self.w, cy + dy * s, r * s, colour)
        self.d.rounded_rectangle((self.x(cx) - 1.3 * s * self.h, self.y(cy), self.x(cx) + 1.3 * s * self.h,
                                  self.y(cy) + 0.55 * s * self.h), radius=0.27 * s * self.h, fill=colour)

    def pine(self, cx, base, height, colour):
        h = self.y(height)
        w = h * 0.42
        x, b = self.x(cx), self.y(base)
        for i in range(3):
            top = b - h * (0.45 + 0.28 * i) - h * 0.1
            bottom = b - h * 0.28 * i
            half = w * (1 - 0.22 * i)
            self.d.polygon([(x, top - h * 0.12), (x - half, bottom), (x + half, bottom)], fill=colour)
        self.d.rectangle((x - w * 0.08, b - h * 0.05, x + w * 0.08, b + h * 0.04), fill=colour)

    def house(self, cx, base, width, height, wall, roof, window, lit=False, chimney=False):
        x, b, w, h = self.x(cx), self.y(base), self.x(width), self.y(height)
        self.d.rectangle((x - w / 2, b - h, x + w / 2, b), fill=wall)
        self.d.polygon([(x - w * 0.62, b - h), (x, b - h - w * 0.5), (x + w * 0.62, b - h)], fill=roof)
        if chimney:
            self.d.rectangle((x + w * 0.2, b - h - w * 0.45, x + w * 0.34, b - h - w * 0.15), fill=roof)
        pane = w * 0.16
        for fx in (-0.25, 0.25):
            wx, wy = x + w * fx, b - h * 0.62
            self.d.rounded_rectangle((wx - pane / 2, wy - pane / 2, wx + pane / 2, wy + pane / 2),
                                     radius=pane * 0.2, fill=SUN if lit else window)
        self.d.rounded_rectangle((x - pane * 0.45, b - h * 0.42, x + pane * 0.45, b), radius=pane * 0.2,
                                 fill=window)

    def shimmer(self, cx, y0, y1, colour, seed=1, spread=0.12, shift=0.0):
        """Light on water: short lines, wide near us and narrow far away."""
        rnd = random.Random(seed)
        steps = 14
        for i in range(steps):
            t = i / steps
            py = self.y(y0 + (y1 - y0) * t)
            half = self.x(spread * (0.25 + t)) * (0.5 + rnd.random() * 0.6)
            off = self.x(math.sin(i * 1.7 + shift * math.tau) * 0.01)
            self.d.rounded_rectangle((self.x(cx) - half + off, py, self.x(cx) + half + off, py + 3 * SS * (1 + t)),
                                     radius=2 * SS, fill=colour)

    def umbrella(self, cx, base, r, colour, pole=DEEP):
        x, b, rr = self.x(cx), self.y(base), self.y(r)
        self.d.line([(x, b), (x, b - rr * 2.2)], fill=pole, width=int(rr * 0.12))
        self.d.pieslice((x - rr * 1.3, b - rr * 2.9, x + rr * 1.3, b - rr * 1.5), 180, 360, fill=colour)

    def boat(self, cx, cy, s, hull, sail):
        x, y, k = self.x(cx), self.y(cy), self.y(s)
        self.d.polygon([(x - k, y), (x + k, y), (x + k * 0.7, y + k * 0.35), (x - k * 0.7, y + k * 0.35)], fill=hull)
        self.d.polygon([(x - k * 0.05, y - k * 0.08), (x - k * 0.05, y - k * 1.6), (x - k * 0.85, y - k * 0.08)],
                       fill=sail)
        self.d.polygon([(x + k * 0.05, y - k * 0.08), (x + k * 0.05, y - k * 1.3), (x + k * 0.6, y - k * 0.08)],
                       fill=mix(sail, hull, 0.25))

    def reflect(self, y_line, colour, strength=0.35):
        """Mirror everything above y_line into the water below it, tinted."""
        cut = int(self.y(y_line))
        above = self.im.crop((0, max(0, 2 * cut - self.h), self.w, cut)).transpose(Image.FLIP_TOP_BOTTOM)
        tint = Image.blend(above, Image.new("RGB", above.size, colour), 1 - strength)
        self.im.paste(tint, (0, cut))

    def image(self) -> Image.Image:
        return self.im.resize(self.size, Image.LANCZOS)


# --------------------------------------------------------------- scenes ---

def beach_sunset(c: Canvas, t: float = 0.0) -> None:
    c.gradient(CREAM, ROSE, 0, 0.6, (0.55, APRICOT))
    c.glow(0.62, 0.5, 0.26, SUN, 0.8)
    c.disc(0.62, 0.52, 0.13, SUN)
    c.gradient(PLUM, DEEP, 0.58, 1.0, (0.5, AUBERGINE))
    c.shimmer(0.62, 0.6, 0.86, SUN, seed=3, shift=t)
    for i, (bx, by) in enumerate(((0.22, 0.2), (0.27, 0.24), (0.31, 0.18))):
        k = c.y(0.012)
        x, y = c.x(bx + 0.02 * math.sin(t * math.tau + i)), c.y(by)
        c.d.line([(x - k * 2, y - k), (x, y), (x + k * 2, y - k)], fill=AUBERGINE, width=int(k * 0.5), joint="curve")
    c.ridge(0.88, 0.02, 0.8, 0.4, SAND)
    c.ridge(0.93, 0.015, 1.3, 1.9, mix(SAND, APRICOT, 0.5))


def mountains(c: Canvas, t: float = 0.0) -> None:
    c.gradient(LILAC, CREAM, 0, 0.62)
    c.disc(0.78, 0.2, 0.06, SUN)
    for (px, top, half, colour) in ((0.22, 0.18, 0.3, MAUVE), (0.62, 0.12, 0.34, PLUM), (0.9, 0.26, 0.24, MAUVE)):
        c.d.polygon([(c.x(px), c.y(top)), (c.x(px - half), c.y(0.62)), (c.x(px + half), c.y(0.62))], fill=colour)
        cap = 0.32
        c.d.polygon([(c.x(px), c.y(top)), (c.x(px - half * cap), c.y(top + (0.62 - top) * cap)),
                     (c.x(px - half * cap * 0.3), c.y(top + (0.62 - top) * cap * 0.8)),
                     (c.x(px + half * cap * 0.2), c.y(top + (0.62 - top) * cap)),
                     (c.x(px + half * cap), c.y(top + (0.62 - top) * cap * 0.85))], fill=CREAM)
    for i in range(26):
        c.pine(i / 25, 0.63, 0.07 + 0.04 * ((i * 7) % 3) / 2, AUBERGINE)
    c.reflect(0.64, TEAL_DARK, 0.45)
    c.shimmer(0.5, 0.7, 0.95, TEAL_LIGHT, seed=5, spread=0.2, shift=t)


def rooftops(c: Canvas, t: float = 0.0) -> None:
    c.gradient(CREAM, APRICOT, 0, 0.7)
    c.disc(0.2, 0.22, 0.07, SUN)
    c.ridge(0.5, 0.03, 0.7, 1.0, LILAC)
    rnd = random.Random(11)
    walls = (CREAM, LILAC, SAND, (248, 222, 200))
    roofs = (ROSE, PLUM, APRICOT, AUBERGINE)
    for row, (base, height) in enumerate(((0.62, 0.12), (0.8, 0.15), (1.02, 0.19))):
        x = -0.04 + row * 0.03
        while x < 1.08:
            w = 0.1 + rnd.random() * 0.06
            c.house(x + w / 2, base, w, height * (0.8 + rnd.random() * 0.4), rnd.choice(walls),
                    rnd.choice(roofs), AUBERGINE, chimney=rnd.random() < 0.3)
            x += w * 1.12


def beach_umbrellas(c: Canvas, t: float = 0.0) -> None:
    c.gradient(APRICOT, ROSE, 0, 0.6, (0.6, (240, 150, 120)))
    c.disc(0.5, 0.55, 0.16, SUN)
    c.gradient(PLUM, AUBERGINE, 0.6, 0.72)
    c.shimmer(0.5, 0.61, 0.71, SUN, seed=8, spread=0.08)
    c.ridge(0.72, 0.01, 0.6, 0.3, (130, 50, 80))
    for i, (ux, r) in enumerate(((0.12, 0.11), (0.34, 0.08), (0.7, 0.09), (0.9, 0.12))):
        c.umbrella(ux, 0.98, r, DEEP)
        y, x = c.y(0.98), c.x(ux + 0.06)
        c.d.line([(x - c.y(0.06), y), (x, y - c.y(0.05)), (x + c.y(0.05), y - c.y(0.05))], fill=DEEP,
                 width=int(c.y(0.012)))


def cabin(c: Canvas, t: float = 0.0) -> None:
    c.gradient(CREAM, LILAC, 0, 0.6)
    for i, (cx, cy, s) in enumerate(((0.2, 0.18, 0.05), (0.62, 0.12, 0.04), (0.95, 0.24, 0.035))):
        c.cloud((cx + 0.08 * t * (1 + i * 0.3)) % 1.2 - 0.05, cy, s, CREAM)
    c.ridge(0.42, 0.06, 0.7, 0.8, MAUVE)
    c.ridge(0.5, 0.03, 1.4, 2.0, PLUM)
    for i in range(30):
        if not 0.5 < i / 29 < 0.66:
            c.pine(i / 29, 0.6, 0.12 + 0.05 * ((i * 5) % 4) / 3, AUBERGINE)
    c.house(0.58, 0.6, 0.11, 0.1, ROSE, DEEP, DEEP, lit=True, chimney=True)
    for k in range(4):  # chimney smoke drifting up
        p = (t * 2 + k / 4) % 1
        c.disc(0.605 + p * 0.04, 0.44 - p * 0.18, 0.012 + p * 0.02, mix(CREAM, LILAC, p))
    c.reflect(0.61, TEAL_DARK, 0.5)
    c.shimmer(0.58, 0.66, 0.95, TEAL_LIGHT, seed=2, spread=0.15, shift=t)


def night_street(c: Canvas, t: float = 0.0) -> None:
    c.gradient(DEEP, AUBERGINE, 0, 0.8)
    c.stars(60, 9, 0.4)
    c.disc(0.8, 0.16, 0.06, CREAM)
    c.disc(0.82, 0.145, 0.055, DEEP)
    rnd = random.Random(21)
    x = -0.02
    while x < 1.05:
        w, h = 0.12 + rnd.random() * 0.08, 0.35 + rnd.random() * 0.3
        colour = rnd.choice((PLUM, MAUVE, (100, 36, 74)))
        c.d.rectangle((c.x(x), c.y(0.82 - h), c.x(x + w), c.y(0.82)), fill=colour)
        for wy in range(int(h / 0.09)):
            for wx in range(int(w / 0.04)):
                if rnd.random() < 0.5:
                    px, py = x + 0.015 + wx * 0.04, 0.82 - h + 0.04 + wy * 0.09
                    c.d.rectangle((c.x(px), c.y(py), c.x(px + 0.018), c.y(py + 0.045)), fill=SUN)
        x += w + 0.005
    c.gradient(AUBERGINE, DEEP, 0.82, 1.0)
    for lx in (0.15, 0.5, 0.85):
        c.d.line([(c.x(lx), c.y(0.98)), (c.x(lx), c.y(0.62))], fill=DEEP, width=int(c.y(0.012)))
        c.glow(lx, 0.62, 0.08, SUN, 0.7)
        c.disc(lx, 0.62, 0.018, SUN)


def aurora(c: Canvas, t: float = 0.0) -> None:
    c.gradient((44, 14, 40), (94, 39, 80), 0, 1)
    c.stars(110, 3, 0.55)
    glow = Image.new("RGB", (c.w, c.h))
    g = ImageDraw.Draw(glow)
    for i in range(3):
        pts = [(px, c.y(0.24 + i * 0.05) + c.y(0.07) * math.sin(px / c.w * 3 + i + t * math.tau))
               for px in range(0, c.w + 10, 10)]
        g.line(pts, fill=MINT, width=int(c.y(0.045 - i * 0.01)))
    glow = glow.filter(ImageFilter.GaussianBlur(c.y(0.035)))
    c.im.paste(glow, (0, 0), glow.convert("L").point(lambda v: min(255, v * 2)))
    c.ridge(0.62, 0.05, 1.2, 0.5, MAUVE)
    c.ridge(0.72, 0.045, 0.9, 2.0, LILAC)
    c.ridge(0.84, 0.03, 1.5, 3.3, CREAM)


def dunes(c: Canvas, t: float = 0.0) -> None:
    c.gradient(CREAM, APRICOT, 0, 0.7)
    c.disc(0.3, 0.3, 0.08, SUN)
    c.ridge(0.55, 0.05, 1.1, 0.2, ROSE, sharp=0.6)
    c.ridge(0.66, 0.06, 0.8, 1.6, PLUM, sharp=0.6)
    c.ridge(0.78, 0.05, 1.3, 2.8, AUBERGINE, sharp=0.6)
    c.ridge(0.9, 0.03, 0.7, 4.0, DEEP, sharp=0.6)


def forest(c: Canvas, t: float = 0.0) -> None:
    c.gradient(CREAM, LILAC, 0, 1)
    c.disc(0.7, 0.25, 0.09, (255, 236, 200))
    for row, (base, colour, height, n) in enumerate(((0.55, LILAC, 0.14, 24), (0.68, MAUVE, 0.18, 20),
                                                       (0.82, AUBERGINE, 0.22, 16), (0.98, DEEP, 0.28, 12))):
        c.ridge(base, 0.01, 1, row, colour)
        for i in range(n + 1):
            c.pine((i + 0.5 * (row % 2)) / n, base + 0.01, height * (0.8 + 0.4 * ((i * 7 + row) % 5) / 4), colour)
        fog = Image.new("L", (c.w, c.h), 0)
        ImageDraw.Draw(fog).rectangle((0, c.y(base - 0.02), c.w, c.y(base + 0.04)), fill=50)
        c.im.paste(Image.new("RGB", (c.w, c.h), CREAM), (0, 0), fog.filter(ImageFilter.GaussianBlur(c.y(0.03))))


def ocean(c: Canvas, t: float = 0.0) -> None:
    c.gradient(TEAL_LIGHT, CREAM, 0, 0.45)
    c.disc(0.25, 0.22, 0.07, SUN)
    c.cloud(0.7, 0.15, 0.04, CREAM)
    for i, colour in enumerate((TEAL, mix(TEAL, TEAL_DARK, 0.4), TEAL_DARK, mix(TEAL_DARK, DEEP, 0.4))):
        base = 0.45 + i * 0.14
        c.ridge(base, 0.02 + i * 0.006, 2 + i, i * 1.3 + t * math.tau, colour)
        pts = [(px, c.y(base) + c.y(0.02 + i * 0.006) * (math.sin(px / c.w * (2 + i) * math.tau + i * 1.3 + t * math.tau)
                                                           + 0.4 * math.sin(px / c.w * (2 + i) * 2.7 * math.tau + (i * 1.3 + t * math.tau) * 2)))
               for px in range(0, c.w + 8, 8)]
        c.d.line(pts, fill=CREAM, width=int(c.y(0.006)), joint="curve")


def night_hills(c: Canvas, t: float = 0.0) -> None:
    c.gradient(DEEP, MAUVE, 0, 0.8)
    c.stars(140, 17, 0.6)
    c.glow(0.72, 0.22, 0.12, LILAC, 0.5)
    c.disc(0.72, 0.22, 0.07, CREAM)
    c.ridge(0.6, 0.05, 0.8, 0.9, PLUM)
    c.ridge(0.72, 0.04, 1.1, 2.4, AUBERGINE)
    c.house(0.3, 0.7, 0.06, 0.06, MAUVE, DEEP, DEEP, lit=True)
    c.ridge(0.85, 0.03, 0.7, 3.6, DEEP)


# The icon's own colours: its three sheets and its folder.
SHEET_1, SHEET_2, SHEET_3 = (119, 33, 111), (233, 84, 32), (246, 163, 27)
FOLDER_FRONT, FOLDER_BACK, FOLDER_EDGE = (248, 242, 234), (185, 168, 147), (143, 124, 103)


def mascot(c: Canvas, cx: float, base: float, height: float, lantern: bool = True) -> None:
    """Steward's icon come to life: the folder's cream front is a face, its
    three sheets a crest, with small arms and legs. A first draft."""
    d = c.d
    s = c.y(height)
    x, b = c.x(cx), c.y(base)
    u = s / 100  # one unit; the figure is about 100 units tall

    def box(x0, y0, x1, y1, r, fill):
        d.rounded_rectangle((x + x0 * u, b + y0 * u, x + x1 * u, b + y1 * u), radius=r * u, fill=fill)

    box(-16, -14, -6, 0, 5, FOLDER_EDGE)  # legs
    box(6, -14, 16, 0, 5, FOLDER_EDGE)
    box(-22, -4, -4, 1, 3, DEEP)  # shoes
    box(4, -4, 22, 1, 3, DEEP)
    d.polygon([(x - 38 * u, b - 30 * u), (x - 38 * u, b - 104 * u), (x - 14 * u, b - 104 * u), (x - 8 * u, b - 98 * u),
               (x + 38 * u, b - 98 * u), (x + 38 * u, b - 30 * u)], fill=FOLDER_BACK)  # the folder's back and tab
    for i, colour in enumerate((SHEET_1, SHEET_2, SHEET_3)):  # the crest
        top = -94 + i * 9
        box(-30, top, 30, top + 30, 4, colour)
        box(-30, top, 30, top + 1.6, 1, mix(colour, (255, 255, 255), 0.35))
    box(-40, -62, 40, -10, 9, FOLDER_EDGE)  # the front, with its shadow edge
    box(-40, -66, 40, -14, 9, FOLDER_FRONT)
    for ex in (-15, 15):  # eyes, looking up
        box(ex - 5, -52, ex + 5, -40, 5, DEEP)
        box(ex - 2, -50, ex + 1, -46, 2, (255, 255, 255))
    d.arc((x - 9 * u, b - 44 * u, x + 9 * u, b - 30 * u), 20, 160, fill=DEEP, width=max(2, int(2.6 * u)))
    for cheek in (-27, 27):
        box(cheek - 5, -38, cheek + 5, -33, 3, mix(FOLDER_FRONT, ROSE, 0.55))
    d.line([(x - 40 * u, b - 40 * u), (x - 54 * u, b - 26 * u)], fill=FOLDER_EDGE, width=int(6 * u))  # arms
    d.line([(x + 40 * u, b - 40 * u), (x + 54 * u, b - 56 * u)], fill=FOLDER_EDGE, width=int(6 * u))
    if lantern:
        hx, hy = (cx * c.w + 54 * u) / c.w, (b - 58 * u) / c.h
        c.glow(hx, hy + 16 * u / c.h, 0.06, SUN, 0.75)
        d.line([(x + 54 * u, b - 58 * u), (x + 54 * u, b - 50 * u)], fill=DEEP, width=int(2 * u))
        box(46, -50, 62, -30, 4, DEEP)
        box(49, -47, 59, -33, 3, SUN)


def mascot_night(c: Canvas, t: float = 0.0) -> None:
    """The night hills, with the mascot sitting up on the near one."""
    night_hills(c, t)
    mascot(c, 0.62, 0.8, 0.24)


def lighthouse(c: Canvas, t: float = 0.0) -> None:
    c.gradient(TEAL_LIGHT, CREAM, 0, 0.55)
    c.cloud(0.25, 0.16, 0.045, CREAM)
    c.cloud(0.8, 0.26, 0.035, CREAM)
    c.gradient(TEAL, TEAL_DARK, 0.55, 1.0)
    for k in range(5):
        y = 0.62 + k * 0.08
        c.d.line([(c.x(0.05 + k * 0.03), c.y(y)), (c.x(0.25 + k * 0.05), c.y(y))], fill=TEAL_LIGHT, width=SS * 2)
    cliff = [(c.x(0.45), c.h), (c.x(0.5), c.y(0.62)), (c.x(0.58), c.y(0.5)), (c.x(0.7), c.y(0.45)),
             (c.x(1.0), c.y(0.42)), (c.w, c.h)]
    c.d.polygon(cliff, fill=PLUM)
    c.d.polygon([(c.x(0.58), c.y(0.5)), (c.x(0.7), c.y(0.45)), (c.x(1.0), c.y(0.42)), (c.x(1.0), c.y(0.47)),
                 (c.x(0.7), c.y(0.5)), (c.x(0.6), c.y(0.55))], fill=TEAL_DARK)  # grass on top
    x, b = 0.76, 0.46
    for i in range(5):  # the tower, in bands
        y0, y1 = b - 0.06 * (i + 1), b - 0.06 * i
        w0, w1 = 0.032 - 0.003 * (i + 1), 0.032 - 0.003 * i
        c.d.polygon([(c.x(x - w1), c.y(y1)), (c.x(x - w0), c.y(y0)), (c.x(x + w0), c.y(y0)), (c.x(x + w1), c.y(y1))],
                    fill=CREAM if i % 2 == 0 else SHEET_2)
    c.d.rectangle((c.x(x - 0.022), c.y(b - 0.36), c.x(x + 0.022), c.y(b - 0.3)), fill=SUN)
    c.d.polygon([(c.x(x - 0.03), c.y(b - 0.36)), (c.x(x), c.y(b - 0.42)), (c.x(x + 0.03), c.y(b - 0.36))], fill=DEEP)
    c.house(0.88, 0.45, 0.07, 0.06, CREAM, AUBERGINE, AUBERGINE)
    c.boat(0.2, 0.7, 0.035, DEEP, CREAM)


def aerial_beach(c: Canvas, t: float = 0.0) -> None:
    """A beach seen from a drone: sea on the left, foam rolling in, sand with
    umbrellas, towels and people, palms and their shadows on the right."""
    rnd = random.Random(7)
    sea_deep, sea_mid, sea_light = (12, 110, 128), (24, 168, 170), (110, 214, 204)
    for px in range(0, c.w, 4):  # the sea: deep on the left, clear by the shore
        u = px / c.w
        colour = mix(sea_deep, sea_mid, min(1, u / 0.18)) if u < 0.18 else mix(sea_mid, sea_light, min(1, (u - 0.18) / 0.12))
        c.d.rectangle((px, 0, px + 4, c.h), fill=colour)

    def edge(x0, wobble, phase):
        return [(c.x(x0 + wobble * math.sin(v * 9 + phase) + wobble * 0.5 * math.sin(v * 23 + phase)), c.y(v))
                for v in [i / 80 - 0.0125 for i in range(83)]]

    wet, dry = (214, 176, 128), (240, 214, 176)
    c.d.polygon(edge(0.3, 0.012, 1) + [(c.w, c.h + 20), (c.w, -20)], fill=wet)
    c.d.polygon(edge(0.34, 0.01, 2) + [(c.w, c.h + 20), (c.w, -20)], fill=dry)
    for k in range(4):  # foam: lines that roll in towards the sand and fade
        p = (t + k / 4) % 1
        line = edge(0.18 + p * 0.13, 0.008 + 0.004 * p, 1 + p * 0.6)
        width = int(c.y(0.004 + 0.008 * math.sin(p * math.pi)))
        c.d.line(line, fill=mix(sea_light, (255, 255, 255), 0.5 + 0.5 * p), width=max(SS, width), joint="curve")
    c.d.line(edge(0.302, 0.012, 1), fill=(255, 255, 255), width=int(c.y(0.01)), joint="curve")
    for _ in range(90):  # the wrack line: little dark bits along the shore
        v = rnd.random()
        px = c.x(0.36 + 0.012 * math.sin(v * 9 + 2) + rnd.random() * 0.012)
        c.d.ellipse((px, c.y(v), px + 2 * SS, c.y(v) + 2 * SS), fill=(150, 120, 90))
    for _ in range(7):  # swimmers
        sx, sy = 0.1 + rnd.random() * 0.17, rnd.random()
        bob = 0.004 * math.sin(t * math.tau + sx * 40)
        c.disc(sx, sy + bob, 0.012, mix(sea_mid, (255, 255, 255), 0.6))
        c.disc(sx, sy + bob, 0.006, rnd.choice((DEEP, SHEET_2, AUBERGINE)))
    palette = (SHEET_1, SHEET_2, SHEET_3, TEAL, ROSE, CREAM)
    shade = (196, 164, 124)
    for _ in range(9):  # umbrellas, with towels and people beside them
        ux, uy, r = 0.4 + rnd.random() * 0.36, 0.05 + rnd.random() * 0.9, 0.034 + rnd.random() * 0.012
        c.disc(ux + 0.012, uy + 0.03, r, shade)
        cx, cy, rr = c.x(ux), c.y(uy), c.y(r)
        colours = rnd.sample(palette, 3)
        for seg in range(8):
            c.d.pieslice((cx - rr, cy - rr, cx + rr, cy + rr), seg * 45, seg * 45 + 45, fill=colours[seg % 3])
        c.disc(ux, uy, 0.004, DEEP)
        tx, ty = ux + rnd.choice((-1, 1)) * 0.05, uy + rnd.random() * 0.04
        towel = Image.new("RGBA", (int(c.y(0.04)), int(c.y(0.08))), rnd.choice(palette))
        stripe = ImageDraw.Draw(towel)
        for k in range(0, towel.height, int(c.y(0.016))):
            stripe.rectangle((0, k, towel.width, k + int(c.y(0.006))), fill=(255, 255, 255, 200))
        towel = towel.rotate(rnd.randint(-40, 40), expand=True)
        c.im.paste(towel, (int(c.x(tx)), int(c.y(ty))), towel)
        c.disc(tx + 0.012, ty + 0.03, 0.009, rnd.choice((DEEP, AUBERGINE, SHEET_2, TEAL_DARK)))
        c.disc(tx + 0.012, ty + 0.012, 0.006, (120, 80, 60))
    for _ in range(16):  # people walking about
        px, py = 0.33 + rnd.random() * 0.45, rnd.random()
        c.disc(px, py + 0.012, 0.008, rnd.choice((DEEP, SHEET_1, SHEET_2, TEAL_DARK, ROSE)))
        c.disc(px, py, 0.005, (120, 80, 60))
    frond, frond_dark = (36, 120, 96), (20, 84, 72)
    promenade = [(c.x(0.86 + 0.02 * math.sin(v * 5)), c.y(v)) for v in [i / 40 - 0.05 for i in range(44)]]
    c.d.polygon(promenade + [(c.w, c.h + 20), (c.w, -20)], fill=(232, 226, 214))
    c.d.line(promenade, fill=(200, 190, 175), width=int(c.y(0.01)))
    for k in range(6):  # palms seen from above, and their shadows
        px, py = 0.82 + (k % 2) * 0.05, 0.08 + k * 0.17
        for dx, dy, colour in ((0.035, 0.05, shade), (0.0, 0.0, frond)):
            for leaf in range(9):
                angle = leaf / 9 * math.tau + k
                ex, ey = math.cos(angle) * c.y(0.09), math.sin(angle) * c.y(0.09)
                x0, y0 = c.x(px + dx), c.y(py + dy)
                c.d.polygon([(x0, y0), (x0 + ex * 0.5 - ey * 0.12, y0 + ey * 0.5 + ex * 0.12), (x0 + ex, y0 + ey),
                             (x0 + ex * 0.5 + ey * 0.12, y0 + ey * 0.5 - ex * 0.12)], fill=colour)
        c.disc(px, py, 0.012, frond_dark)


PICTURES = {  # file -> (scene, size)
    "beach-sunset.jpg": (beach_sunset, (960, 640)),
    "mountains.jpg": (mountains, (960, 640)),
    "holiday-0.jpg": (rooftops, (960, 640)),
    "holiday-1.jpg": (beach_umbrellas, (960, 640)),
    "holiday-2.jpg": (lighthouse, (960, 640)),
    "holiday-3.jpg": (cabin, (960, 640)),
    "holiday-4.jpg": (night_street, (960, 640)),
    "wallpaper-4k.png": (aurora, (960, 540)),
    "wallpaper-1.png": (dunes, (960, 540)),
    "wallpaper-2.png": (forest, (960, 540)),
    "wallpaper-3.png": (ocean, (960, 540)),
    "wallpaper-4.png": (mascot_night, (960, 540)),
}
# Videos: file -> scene; t runs from 0 to 1 over the clip.
VIDEOS = {"team-offsite.mp4": cabin, "holiday-video.mp4": aerial_beach}
# Screenshots of Steward itself: file -> screenshot in docs/screenshots.
SCREENSHOTS = {
    "screenshot-downloads.png": "appearance-dark.png",
    "screenshot-1.png": "tips-light.png",
    "screenshot-2.png": "free-up-space-dark.png",
    "screenshot-3.png": "palette-light.png",
}
# Screen recordings: file -> the screenshot their frames come from.
SCREENCASTS = {
    "screencast-april.webm": "tidy-light.png",
    "screencast-october.webm": "dual-pane-dark.png",
}


def cover(image: Image.Image, size: tuple[int, int]) -> Image.Image:
    """Scale and centre-crop to exactly `size`."""
    w, h = size
    scale = max(w / image.width, h / image.height)
    image = image.resize((round(image.width * scale), round(image.height * scale)), Image.LANCZOS)
    left, top = (image.width - w) // 2, (image.height - h) // 2
    return image.crop((left, top, left + w, top + h))


def save_png(image: Image.Image, path: Path) -> None:
    image.quantize(256, method=Image.Quantize.LIBIMAGEQUANT, dither=Image.Dither.FLOYDSTEINBERG).save(
        path, "PNG", optimize=True)


def draw(scene, size, t=0.0) -> Image.Image:
    canvas = Canvas(*size)
    scene(canvas, t)
    return canvas.image()


def logo(path: Path) -> None:
    """An invented studio mark: three wind lines on a teal tile."""
    big = 1024
    tile = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    # A diagonal gradient: rotate a bigger one and keep its middle, so no
    # corner is left unfilled.
    gradient = Image.linear_gradient("L").resize((big * 2, big * 2)).rotate(45)
    gradient = gradient.crop((big // 2, big // 2, big // 2 + big, big // 2 + big))
    teal = Image.composite(Image.new("RGB", (big, big), TEAL_DARK), Image.new("RGB", (big, big), TEAL), gradient)
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle((32, 32, big - 32, big - 32), radius=220, fill=255)
    tile.paste(teal, (0, 0), mask)
    draw_ = ImageDraw.Draw(tile)
    for y, start, end in ((330, 220, 760), (512, 300, 820), (694, 220, 640)):
        draw_.rounded_rectangle((start, y - 38, end, y + 38), radius=38, fill=(255, 255, 255, 255))
    tile.filter(ImageFilter.SMOOTH).resize((256, 256), Image.LANCZOS).save(path, "PNG", optimize=True)


def encode(frames, size, out: Path, codec: list[str]) -> None:
    w, h = size
    ffmpeg = subprocess.Popen(
        ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
         "-s", f"{w}x{h}", "-r", "25", "-i", "-", "-vf", "format=yuv420p", "-an", "-map_metadata", "-1",
         "-fflags", "+bitexact", *codec, str(out)], stdin=subprocess.PIPE)
    for frame in frames:
        ffmpeg.stdin.write(frame.convert("RGB").tobytes())
    ffmpeg.stdin.close()
    if ffmpeg.wait():
        raise SystemExit(f"ffmpeg failed on {out.name}")


def push_in(still: Image.Image, size, count):
    """A screen recording's stand-in: the screen, slowly closer."""
    w, h = size
    for i in range(count):
        z = 1 + 0.06 * i / count
        cw, ch = round(still.width / z), round(still.height / z)
        left, top = (still.width - cw) // 2, (still.height - ch) // 2
        yield still.crop((left, top, left + cw, top + ch)).resize((w, h), Image.LANCZOS)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (scene, size) in PICTURES.items():
        picture = draw(scene, size)
        if name.endswith(".png"):
            save_png(picture, OUT / name)
        else:
            picture.save(OUT / name, "JPEG", quality=90, optimize=True)
    for name, source in SCREENSHOTS.items():
        save_png(cover(Image.open(SHOTS / source).convert("RGB"), (1280, 800)), OUT / name)
    logo(OUT / "logo-final.png")

    x264 = ["-c:v", "libx264", "-preset", "slow", "-crf", "26", "-profile:v", "main", "-movflags", "+faststart"]
    frames = 75
    for name, scene in VIDEOS.items():
        encode((draw(scene, (960, 540), i / frames) for i in range(frames)), (960, 540), OUT / name, x264)
    vp9 = ["-c:v", "libvpx-vp9", "-b:v", "0", "-crf", "42", "-row-mt", "1", "-deadline", "good"]
    for name, source in SCREENCASTS.items():
        still = cover(Image.open(SHOTS / source).convert("RGB"), (1280, 800))
        encode(push_in(still, (960, 600), 50), (960, 600), OUT / name, vp9)

    (OUT / "SOURCES.md").write_text(
        "# Where the fixture media comes from\n\n"
        "Made by `tests/tools/make_fixture_media.py`; `docker/scripts/make-fixture-home` copies\n"
        "these files into the fixture home. Do not edit them by hand: change the script and run\n"
        "it again.\n\n"
        "## Pictures and videos\n\n"
        "Illustrations drawn by the script in Steward's colours, for this project. No photos,\n"
        "no outside artwork.\n\n"
        + "\n".join(f"- `{n}`: {scene.__name__.replace('_', ' ')}" for n, (scene, _) in PICTURES.items())
        + "\n" + "\n".join(f"- `{n}`: {scene.__name__.replace('_', ' ')}, moving" for n, scene in VIDEOS.items())
        + "\n\n## Screenshots and screen recordings\n\n"
        "Steward's own screenshots from `docs/screenshots/` (GPL-3.0-or-later, like the rest\n"
        "of this repository):\n\n"
        + "\n".join(f"- `{n}` from `{s}`" for n, s in {**SCREENSHOTS, **SCREENCASTS}.items())
        + "\n\n## Logo\n\n`logo-final.png` is drawn by the script: an invented mark, not anyone's brand.\n")
    for path in sorted(OUT.iterdir()):
        print(f"{path.stat().st_size // 1024:6} KiB  {path.name}")


if __name__ == "__main__":
    main()
