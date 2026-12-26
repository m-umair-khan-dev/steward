# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Theme colours meet WCAG 2.2 AA (P11-T03 to T05).

Reads the colours from crates/app/qml/Theme.qml and repeats its OKLCH and
contrast maths (ensureContrast, fromOklch) in Python, then checks every rule
the theme promises: text roles 4.5:1 on every surface, white on every accent
fill and file badge 4.5:1 (Ubuntu's own accents too), kind colours 3:1 on
dark cards, red kept for danger, and no colour written outside Theme.qml.
"""

import math
import re
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parents[2]
QML = REPO / "crates" / "app" / "qml"
THEME = (QML / "Theme.qml").read_text()

# --- the maths, as in Theme.qml ----------------------------------------------------------------

def rgb(hexcolor):
    h = hexcolor.lstrip("#")
    return [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]


def _lin(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def _gam(c):
    return 12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055


def luminance(c):
    r, g, b = (_lin(v) for v in c)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a, b):
    x, y = luminance(a), luminance(b)
    return (max(x, y) + 0.05) / (min(x, y) + 0.05)


def to_oklch(c):
    r, g, b = (_lin(v) for v in c)
    l = math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    m = math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    s = math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    L = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s
    A = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
    B = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
    return L, math.hypot(A, B), math.atan2(B, A)


def _rgb(L, C, h):
    A, B = C * math.cos(h), C * math.sin(h)
    l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3
    m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3
    s = (L - 0.0894841775 * A - 1.2914855480 * B) ** 3
    return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s]


def from_oklch(L, C, h):
    out = _rgb(L, C, h)
    while C > 0 and any(v < -0.0001 or v > 1.0001 for v in out):
        C = max(0, C - 0.004)
        out = _rgb(L, C, h)
    return [min(1, max(0, _gam(min(1, max(0, v))))) for v in out]


def ensure_contrast(c, against, ratio):
    if contrast(c, against) >= ratio:
        return c
    lighten = luminance(against) < 0.18
    L, C, h = to_oklch(c)
    out = c
    for _ in range(200):
        if contrast(out, against) >= ratio:
            break
        L = min(1, L + 0.005) if lighten else max(0, L - 0.005)
        out = from_oklch(L, C, h)
        if L <= 0 or L >= 1:
            break
    return out


WHITE = rgb("#ffffff")

# --- what Theme.qml says -------------------------------------------------------------------------

# Aqua Splash's palettes (P11-T10): name -> {role: [light, dark], marks: [...]}.
PALETTE_BLOCK = THEME.split("property var palettes:")[1].split("\n    })")[0]
PALETTES = {
    name: {role: [rgb(c) for c in re.findall(r'"(#\w+)"', values)]
           for role, values in re.findall(r'(\w+): \[([^\]]*)\]', body)}
    for name, body in re.findall(r'"([\w-]+)": \{(.*?)\n        \}', PALETTE_BLOCK, re.S)
}
# Every shade of every pick(...) role: the warm default, plain neutrals
# (Ubuntu's accent and the other colours), and each Aqua Splash palette.
MODES = ("warm light", "warm dark", "plain light", "plain dark",
         *(f"{name} {side}" for name in PALETTES for side in ("light", "dark")))


def picked(role):
    """pick(role, warmLight, warmDark, plainLight, plainDark), plus the role's
    shades in every Aqua Splash palette."""
    # muted and faint are picked as mutedBase and faintBase, then raised by
    # "Stronger contrast" (T39); the picked shades are what is checked here.
    found = re.search(rf'property color {role}(?:Base)?: pick\("{role}", ("#\w+"), ("#\w+"), ("#\w+"), ("#\w+")\)', THEME)
    assert found, f"{role} is not a pick(...) role"
    shades = dict(zip(MODES[:4], (rgb(v.strip('"')) for v in found.groups())))
    for name, palette in PALETTES.items():
        assert role in palette and len(palette[role]) == 2, f"palette {name} has no light and dark {role}"
        shades[f"{name} light"], shades[f"{name} dark"] = palette[role]
    return shades


def test_aqua_splash_has_its_six_palettes():
    assert list(PALETTES) == ["surf-turf", "space", "medley", "destinations", "birds", "pool"]
    assert 'property string palette: "surf-turf"' in THEME, "Surf & Turf is the default"


SURFACES = {role: picked(role) for role in ("bg", "pane", "sidebar", "card", "sunken", "paneSide")}
ACCENTS = {m.group(1): [rgb(m.group(i)) for i in range(2, 6)]
           for m in re.finditer(r'(\w+):\s+\["(#\w+)", "(#\w+)", "(#\w+)", "(#\w+)"\]', THEME)}
KINDS = {k: rgb(v) for k, v in re.findall(r'(\w+): "(#\w+)"', THEME.split("kindBase")[1].split("})")[0])}
# Ubuntu's accent colours (Settings › Appearance) and GNOME's blue.
SYSTEM_ACCENTS = {"orange": "#e95420", "bark": "#787859", "sage": "#657b69", "olive": "#4b8501",
                  "viridian": "#03875b", "prussian": "#308280", "blue": "#0073e5", "purple": "#7764d8",
                  "magenta": "#b34cb3", "red": "#da3450", "yellow": "#c88800", "gnome blue": "#3584e4"}


def worst(color, mode):
    return min(contrast(color, s[mode]) for s in SURFACES.values())


@pytest.mark.parametrize("mode", MODES)
@pytest.mark.parametrize("role,ratio", [("ink", 7.0), ("muted", 4.5), ("faint", 4.5)])
def test_text_roles_are_readable_on_every_surface(role, ratio, mode):
    assert worst(picked(role)[mode], mode) >= ratio


@pytest.mark.parametrize("mode", MODES)
def test_text_levels_stay_distinct(mode):
    L = {r: to_oklch(picked(r)[mode])[0] for r in ("ink", "muted", "faint")}
    assert abs(L["ink"] - L["muted"]) > 0.08 and abs(L["muted"] - L["faint"]) > 0.06


@pytest.mark.parametrize("name", ["steward", "blue", "teal", "green", "orange", "rose", "graphite",
                                  *(f"aqua:{p}" for p in PALETTES)])
@pytest.mark.parametrize("dark", [False, True])
def test_white_on_every_accent_fill_and_accent_text(name, dark):
    side = "dark" if dark else "light"
    if name.startswith("aqua:"):
        palette = name.split(":", 1)[1]
        marks, mode = PALETTES[palette]["marks"], f"{palette} {side}"
    else:
        marks = ACCENTS[name]
        mode = ("warm " if name == "steward" else "plain ") + side
    accent, text = marks[1 if dark else 0], marks[3 if dark else 2]
    fill = ensure_contrast(accent, WHITE, 4.6)
    assert contrast(WHITE, fill) >= 4.5
    assert contrast(fill, SURFACES["bg"][mode]) >= 3.0, "the fill still stands out"
    assert worst(ensure_contrast(text, SURFACES["sunken"][mode], 4.5), mode) >= 4.5


@pytest.mark.parametrize("name", list(SYSTEM_ACCENTS))
@pytest.mark.parametrize("dark", [False, True])
def test_system_accents_get_readable_shades(name, dark):
    base = rgb(SYSTEM_ACCENTS[name])
    mode = "plain dark" if dark else "plain light"
    text = ensure_contrast(base, SURFACES["sunken"][mode], 4.5)
    assert worst(text, mode) >= 4.5
    assert contrast(WHITE, ensure_contrast(base, WHITE, 4.6)) >= 4.5


@pytest.mark.parametrize("kind", list(KINDS))
def test_kind_colours(kind):
    base = KINDS[kind]
    assert contrast(WHITE, ensure_contrast(base, WHITE, 4.5)) >= 4.5, "badge text"
    for mode in ("warm dark", "plain dark", *(f"{p} dark" for p in PALETTES)):
        assert contrast(ensure_contrast(base, SURFACES["card"][mode], 3.0), SURFACES["card"][mode]) >= 3.0
    L, C, h = to_oklch(base)
    assert abs(to_oklch(from_oklch(0.78, C * 0.75, h))[0] - 0.78) < 0.01, "light tints share one lightness"


def glass_ink(base, deep=None):
    """Theme.glass(): the ink on a folder's light glass front, and the spots
    it sits on: the darkest (the light tint at 70% over the folder's deep
    back) and the lightest (over a white sheet)."""
    deep = base if deep is None else deep
    L, C, h = to_oklch(base)
    light = from_oklch(0.78, C * 0.75, h)
    darkest = [l * 0.7 + d * 0.3 for l, d in zip(light, deep)]
    lightest = [v * 0.7 + 0.3 for v in light]
    return ensure_contrast(base, darkest, 4.8), darkest, lightest


# Every colour a folder can take: the kind colours, Steward's accents, Ubuntu's
# system accents, Aqua Splash's folder colour and each palette's marks.
FOLDER_COLOURS = {
    **{f"kind {k}": c for k, c in KINDS.items()},
    **{f"accent {k}": v[0] for k, v in ACCENTS.items()},
    **{f"system {k}": rgb(v) for k, v in SYSTEM_ACCENTS.items()},
    "aqua folder": rgb(re.search(r'property color aquaFolder: "(#\w+)"', THEME).group(1)),
    **{f"{p} mark {i}": c for p, pal in PALETTES.items() for i, c in enumerate(pal.get("marks", []))},
}


@pytest.mark.parametrize("name", list(FOLDER_COLOURS))
def test_folder_count_is_readable_on_the_glass(name):
    """P11-T30: the count ("13 items") and the "i" on a folder's glass front
    were white over the light tint, about 2:1. They take Theme.glass()."""
    base = FOLDER_COLOURS[name]
    # The folder's back is the kind colour, lifted on dark cards in dark mode.
    backs = [base, *(ensure_contrast(base, SURFACES["card"][m], 3.0)
                     for m in ("warm dark", "plain dark", *(f"{p} dark" for p in PALETTES)))]
    for back in backs:
        ink, darkest, lightest = glass_ink(base, back)
        assert contrast(ink, darkest) >= 4.5, "readable over the darkest spot (W3C F83)"
        assert contrast(ink, lightest) >= 4.5
    assert contrast(WHITE, lightest) < 3, "white really was unreadable there (the reason for the ink)"


def test_glass_folder_uses_the_glass_ink():
    folder = (QML / "GlassFolder.qml").read_text()
    assert "Theme.glass(kind)" in folder
    # The count's text line (it says "Empty" instead for an empty folder, F18).
    lines = folder.splitlines()
    count = next(lines[i + 1] for i, line in enumerate(lines) if "text:" in line and "root.count" in line)
    assert "root.ink" in count, "the count is drawn in the glass ink"
    assert 'name: "info"; size: 16; color: root.ink' in folder, "so is the info mark"


def test_red_is_kept_for_danger():
    danger = rgb(re.search(r'property color danger: "(#\w+)"', THEME).group(1))
    hue = lambda c: math.degrees(to_oklch(c)[2]) % 360
    assert contrast(WHITE, danger) >= 4.5
    for kind, color in KINDS.items():
        far = abs(hue(color) - hue(danger)) > 12 or to_oklch(color)[1] < 0.08
        assert far, f"{kind} looks like the danger red"


def test_no_role_name_looks_like_a_signal_handler():
    """QML reads any name "on" + capital letter as a signal handler, so a
    property called onAccent stops Theme.qml (and the whole app) loading."""
    bad = re.findall(r'(?:property \w+|function) (on[A-Z]\w*)', THEME)
    assert not bad, f"rename {bad}: on + capital letter is a signal handler in QML"


def test_colours_are_only_written_in_theme():
    allowed = {"Theme.qml", "FxShadow.qml"}  # FxShadow: the effect's default, always overridden
    pattern = re.compile(r'"#[0-9a-fA-F]{6}"|Qt\.rgba\(|Qt\.hsla\(|"white"|"black"')
    found = [f"{f.name}:{n}" for f in QML.glob("*.qml") if f.name not in allowed
             for n, line in enumerate(f.read_text().splitlines(), 1) if pattern.search(line)]
    assert not found, "use a Theme role: " + ", ".join(found)


@pytest.mark.parametrize("palette", list(PALETTES))
@pytest.mark.parametrize("dark", [False, True])
def test_aqua_splash_selection_and_focus_stand_out(palette, dark):
    """Selection and focus rings use the accent: 3:1 on every palette's
    surfaces. Aqua Splash itself (too pale on light surfaces) is decoration."""
    accent = PALETTES[palette]["marks"][1 if dark else 0]
    assert worst(accent, f"{palette} {'dark' if dark else 'light'}") >= 3.0


# --- Aqua Splash palettes: file-type colours from each palette's own range -------------------

def palette_kinds(name):
    body = re.search(rf'"{name}": \{{(.*?)\n        \}}', PALETTE_BLOCK, re.S).group(1)
    line = re.search(r'kinds: \{([^}]*)\}', body)
    assert line, f"palette {name} has no file-type colours"
    return {k: rgb(v) for k, v in re.findall(r'(\w+): "(#\w+)"', line.group(1))}


def _lab(c):
    L, C, h = to_oklch(c)
    return L, C * math.cos(h), C * math.sin(h)


@pytest.mark.parametrize("palette", list(PALETTES))
def test_palette_kind_colours(palette):
    kinds = palette_kinds(palette)
    assert set(KINDS) - {"folders"} <= set(kinds), "every file type has a colour"
    danger = rgb(re.search(r'property color danger: "(#\w+)"', THEME).group(1))
    hue = lambda c: math.degrees(to_oklch(c)[2]) % 360
    card = PALETTES[palette]["card"][1]
    for kind, color in kinds.items():
        assert contrast(WHITE, ensure_contrast(color, WHITE, 4.5)) >= 4.5, f"{kind}: badge text"
        assert contrast(ensure_contrast(color, card, 3.0), card) >= 3.0, f"{kind}: on dark cards"
        far = min(abs(hue(color) - hue(danger)), 360 - abs(hue(color) - hue(danger))) > 12 \
            or to_oklch(color)[1] < 0.08
        assert far, f"{palette} {kind} looks like the danger red"
    # Neighbouring types stay tellable apart (OKLab distance), Aqua Splash (folders) included.
    colours = list(kinds.items()) + [("folders", rgb("#85ced1"))]
    for (a, ca), (b, cb) in [(x, y) for i, x in enumerate(colours) for y in colours[i + 1:]]:
        assert math.dist(_lab(ca), _lab(cb)) >= 0.055, f"{palette}: {a} and {b} look alike"
