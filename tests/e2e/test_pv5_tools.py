# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""PV5: Pivot's tools inside Steward. Tools… opens the tools wheel for the
selection; a petal opens that tool's window with its options; the result is
put in place by the ops engine, so Undo sends it to the Trash. Compress
runs vips and Edit Metadata runs ExifTool, which the dev image has for
Pivot."""

import json
import shutil
import subprocess
from pathlib import Path

from gi.repository import GLib

from harness.wait import wait_for

TOOLS = "File tools"
MEDIA = Path(__file__).resolve().parents[1] / "fixtures" / "media"
OUT = Path(__file__).resolve().parents[2] / "artifacts" / "pivot"


def picture(home, name="holiday.jpg"):
    folder = home / "Pictures" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "mountains.jpg", folder / name)
    return folder


def open_with_selection(app, folder, name):
    app.open_folder(folder)
    wait_for(lambda: name in app.folder()["items"], f"{name} listed")
    app.select(name)
    wait_for(lambda: app.folder()["selection"] == [name], f"{name} selected")


def names_starting(app, prefix):
    return [n for n in app.a11y_names() if n.startswith(prefix)]


def trashed(home):
    files = home / ".local" / "share" / "Trash" / "files"
    return [p.name for p in files.iterdir()] if files.exists() else []


def open_compress(app):
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Compress", role="menu item", within=TOOLS)
    wait_for(lambda: names_starting(app, "holiday.jpg · "), "the Compress window")


def test_PV5_01_compress_from_the_tools_wheel_by_screen_reader_and_undo(app, home):
    folder = picture(home)
    original = (folder / "holiday.jpg").stat().st_size
    open_with_selection(app, folder, "holiday.jpg")
    open_compress(app)
    # Its options, from Pivot's capabilities, each with a name.
    names = app.a11y_names()
    assert {"A little, best quality", "Balanced", "As small as possible",
            "Remove hidden details such as location and camera"} <= names, names
    app.a11y_click("As small as possible", role="radio button")
    app.a11y_click("Compress", role="button", within="Compress")

    out = folder / "holiday (compressed).jpg"
    wait_for(lambda: out.exists(), "the smaller copy", timeout=30)
    assert out.read_bytes()[:3] == b"\xff\xd8\xff"
    assert out.stat().st_size < original
    assert (folder / "holiday.jpg").stat().st_size == original, "the original stays"
    saved = wait_for(lambda: names_starting(app, "Saved holiday (compressed).jpg"), "the result row")
    assert "smaller" in saved[0], saved
    assert not [p for p in folder.iterdir() if p.name.startswith(".pivot")], "no work folder left"
    wait_for(lambda: "Saved “holiday (compressed).jpg”" in (app.state()["last_toast"] or ""),
             "the toast")

    # Pictures of the window in both looks, to compare by eye.
    app.screenshot(OUT / "tool-light.png")
    app.action("app.color-scheme", GLib.Variant("s", "dark"))
    app.wait_idle()
    app.screenshot(OUT / "tool-dark.png")

    app.press("Escape")
    wait_for(lambda: not names_starting(app, "Saved holiday"), "Escape to close the window")
    app.action("win.undo")
    wait_for(lambda: not out.exists(), "Undo to remove the result")
    assert "holiday (compressed).jpg" in trashed(home), "Undo trashes, never deletes"


def test_PV5_02_the_tool_window_by_keyboard(app, home):
    folder = picture(home)
    open_with_selection(app, folder, "holiday.jpg")
    # Enter on the wheel picks the lit petal; Escape in the window leaves
    # nothing behind.
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.press("Return")
    wait_for(lambda: names_starting(app, "holiday.jpg · "), "Enter to open the window")
    app.press("Escape")
    wait_for(lambda: not names_starting(app, "holiday.jpg · "), "Escape to close it")
    assert sorted(p.name for p in folder.iterdir()) == ["holiday.jpg"]

    # The main button has focus: Enter runs Compress with its defaults, and
    # Enter again closes the window.
    open_compress(app)
    app.press("Return")
    out = folder / "holiday (compressed).jpg"
    wait_for(lambda: out.exists(), "Enter to compress", timeout=30)
    wait_for(lambda: names_starting(app, "Saved holiday (compressed).jpg"), "the result row")
    app.press("Return")
    wait_for(lambda: not names_starting(app, "Saved holiday"), "Enter on Done to close")


def test_PV5_03_files_no_tool_takes_are_told_so(app, home):
    folder = home / "Documents" / "notes"
    folder.mkdir(parents=True)
    (folder / "talk.srt").write_text("1\n00:00:01,000 --> 00:00:02,000\nHi.\n")
    (folder / "fake.jpg").write_text("not a picture")
    open_with_selection(app, folder, "talk.srt")
    app.action("win.pivot-tools")
    wait_for(lambda: "No tool works on this file yet." in app.a11y_names(), "the note")
    assert TOOLS not in app.a11y_names(), "no empty wheel"
    open_with_selection(app, folder, "fake.jpg")
    app.action("win.pivot-tools")
    wait_for(lambda: "Pivot cannot work with “fake.jpg”." in app.a11y_names(),
             "the note naming the file")


def plant_details(path):
    subprocess.run(["exiftool", "-q", "-overwrite_original", "-IFD0:Make=Example Camera",
                    "-GPSLatitude=51.5", "-GPSLatitudeRef=N", "-XMP-dc:Title=Old title",
                    str(path)], check=True)


def details(path) -> dict:
    out = subprocess.run(["exiftool", "-json", "-G1", "-s", str(path)],
                         capture_output=True, text=True, check=True)
    return json.loads(out.stdout)[0]


def open_metadata(app):
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Edit Metadata", role="menu item", within=TOOLS)
    wait_for(lambda: "Search details" in app.a11y_names(), "the Edit Metadata window")


def test_PV5_04_edit_metadata_changes_one_field_removes_another_and_undo(app, home):
    folder = picture(home)
    photo = folder / "holiday.jpg"
    plant_details(photo)
    before = photo.read_bytes()
    open_with_selection(app, folder, "holiday.jpg")
    open_metadata(app)
    # The details, read from the file. Remove All is offered once they are
    # in. The list makes only the rows in view, so fields further down are
    # found with the search box, as a person would.
    wait_for(lambda: (app.locate("Remove All", role="button", within="Edit Metadata")
                      or {}).get("enabled"), "the details read")
    save = app.locate("Save", role="button", within="Edit Metadata")
    assert not save["enabled"], "nothing to save yet"
    # The file's own facts are plain text, not a box.
    app.a11y_focus("Search details")
    app.type_text("FileType")
    wait_for(lambda: "FileType: JPEG" in app.a11y_names(), "the file type, read only")
    assert not app.locate("FileType", role="text", within="Details")

    # Find the location with the search box and remove it by screen reader;
    # then find the title and type a new one by keyboard.
    app.a11y_focus("Search details")
    app.press("ctrl+a")
    app.type_text("GPSLatitude")
    wait_for(lambda: app.locate("Remove GPSLatitude", role="button", within="Details"),
             "the latitude found")
    app.a11y_click("Remove GPSLatitude", role="button", within="Details")
    wait_for(lambda: "Keep GPSLatitude" in app.a11y_names(), "the latitude marked for removal")
    app.a11y_focus("Search details")
    app.press("ctrl+a")
    app.type_text("Title")
    wait_for(lambda: app.locate("Title", role="text", within="Details"), "the title found")
    app.a11y_focus("Title", role="text", within="Details")
    app.press("ctrl+a")
    app.type_text("Summer")
    wait_for(lambda: "2 changes to save." in app.a11y_names(), "two changes counted")
    app.screenshot(OUT / "metadata-light.png")
    app.a11y_click("Save", role="button", within="Edit Metadata")

    out = folder / "holiday (edited).jpg"
    wait_for(lambda: out.exists(), "the edited copy", timeout=30)
    after = details(out)
    assert after.get("XMP-dc:Title") == "Summer", after
    assert "GPS:GPSLatitude" not in after, after
    assert after.get("IFD0:Make") == "Example Camera", "untouched fields stay"
    assert photo.read_bytes() == before, "the original stays"
    wait_for(lambda: "Saved “holiday (edited).jpg”" in (app.state()["last_toast"] or ""),
             "the toast")
    app.screenshot(OUT / "metadata-done-light.png")

    app.press("Escape")
    app.action("win.undo")
    wait_for(lambda: not out.exists(), "Undo to remove the copy")
    assert "holiday (edited).jpg" in trashed(home)


def test_PV5_05_several_files_lose_all_their_details_at_once(app, home):
    folder = picture(home)
    shutil.copy(folder / "holiday.jpg", folder / "beach.jpg")
    for name in ("holiday.jpg", "beach.jpg"):
        plant_details(folder / name)
    app.open_folder(folder)
    wait_for(lambda: {"holiday.jpg", "beach.jpg"} <= set(app.folder()["items"]), "both listed")
    app.select("holiday.jpg", "beach.jpg")
    wait_for(lambda: len(app.folder()["selection"]) == 2, "both selected")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Edit Metadata", role="menu item", within=TOOLS)
    note = "All details will be removed from these 2 files, except orientation and colour profile."
    wait_for(lambda: note in app.a11y_names(), "the note for several files")
    assert "Search details" not in app.a11y_names(), "no editor for several files"
    app.screenshot(OUT / "metadata-batch-light.png")
    app.a11y_click("Save", role="button", within="Edit Metadata")
    for name in ("holiday", "beach"):
        out = folder / f"{name} (no metadata).jpg"
        wait_for(lambda: out.exists(), f"{out.name}", timeout=30)
        left = details(out)
        assert "IFD0:Make" not in left and "XMP-dc:Title" not in left, left
        assert not any(k.startswith("GPS:") for k in left), left


def size_of(picture) -> tuple[int, int]:
    def field(name):
        out = subprocess.run(["vipsheader", "-f", name, str(picture)],
                             capture_output=True, text=True, check=True)
        return int(out.stdout.strip())
    return field("width"), field("height")


def test_PV5_06_resize_by_percentage_shows_only_what_applies(app, home):
    folder = picture(home)
    width, height = size_of(folder / "holiday.jpg")
    open_with_selection(app, folder, "holiday.jpg")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Resize", role="menu item", within=TOOLS)
    wait_for(lambda: "Longest side" in app.a11y_names(), "the Resize window")
    # Sizes in pixels show for a side; a percentage only when asked for.
    assert app.locate("1920 px (Full HD)", role="radio button")
    assert not app.locate("Percentage", role="spin button")
    app.a11y_click("Percentage", role="radio button")
    wait_for(lambda: app.locate("Percentage", role="spin button"), "the percentage")
    assert not app.locate("1920 px (Full HD)", role="radio button"), "pixel sizes hidden"
    app.a11y_click("Resize", role="button", within="Resize")
    out = folder / "holiday (resized).jpg"
    wait_for(lambda: out.exists(), "the resized copy", timeout=30)
    assert size_of(out) == (round(width / 2), round(height / 2))
    assert size_of(folder / "holiday.jpg") == (width, height), "the original stays"


def test_PV5_07_crop_turns_then_cuts_a_shape_by_its_buttons(app, home):
    folder = picture(home)
    width, height = size_of(folder / "holiday.jpg")
    assert (width, height) == (960, 640), "the fixture this counts on"
    open_with_selection(app, folder, "holiday.jpg")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Crop", role="menu item", within=TOOLS)
    wait_for(lambda: "Part to keep" in app.a11y_names(), "the Crop window")
    assert "960 × 640 pixels" in app.a11y_names(), "the whole picture to start"
    # Turning and flipping are the window's buttons, not choices.
    assert not app.locate("Not turned", role="radio button")
    # Turned right, the picture stands 640 wide; 3:2 is then the widest box.
    app.a11y_click("Turn right", role="button")
    wait_for(lambda: "640 × 960 pixels" in app.a11y_names(), "the turned picture")
    app.a11y_click("3:2", role="button")
    wait_for(lambda: "640 × 427 pixels" in app.a11y_names(), "a 3:2 box")
    app.a11y_click("Crop", role="button", within="Crop")
    out = folder / "holiday (cropped).jpg"
    wait_for(lambda: out.exists(), "the cropped copy", timeout=30)
    w, h = size_of(out)
    assert w == 640 and abs(h - 427) <= 1, (w, h)
    assert size_of(folder / "holiday.jpg") == (width, height), "the original stays"


def video_size(video) -> tuple[int, int]:
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0",
                          "-show_entries", "stream=width,height", "-of", "csv=p=0", str(video)],
                         capture_output=True, text=True, check=True)
    width, height = out.stdout.strip().split(",")
    return int(width), int(height)


def test_PV5_08_crop_a_video_on_its_frame(app, home):
    folder = home / "Videos" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "holiday-video.mp4", folder / "trip.mp4")
    assert video_size(folder / "trip.mp4") == (960, 540), "the fixture this counts on"
    open_with_selection(app, folder, "trip.mp4")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Crop", role="menu item", within=TOOLS)
    # Pivot takes a frame to draw the box on.
    wait_for(lambda: "960 × 540 pixels" in app.a11y_names(), "the video's frame", timeout=30)
    app.a11y_click("Square", role="button")
    wait_for(lambda: "540 × 540 pixels" in app.a11y_names(), "a square box")
    app.a11y_click("Crop", role="button", within="Crop")
    out = folder / "trip (cropped).mp4"
    wait_for(lambda: out.exists(), "the cropped video", timeout=60)
    assert video_size(out) == (540, 540)
    assert video_size(folder / "trip.mp4") == (960, 540), "the original stays"


def media_length(media) -> float:
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration",
                          "-of", "csv=p=0", str(media)], capture_output=True, text=True, check=True)
    return float(out.stdout.strip())


def test_PV5_09_trim_a_video_to_typed_times(app, home):
    folder = home / "Videos" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "holiday-video.mp4", folder / "trip.mp4")
    length = media_length(folder / "trip.mp4")
    assert length > 2.5, "the fixture this counts on"
    open_with_selection(app, folder, "trip.mp4")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Trim", role="menu item", within=TOOLS)
    # The timeline reads how long the video is; all of it is kept to start.
    wait_for(lambda: app.locate("Start handle"), "the timeline", timeout=30)
    trim = app.locate("Trim", role="button", within="Trim")
    assert not trim["enabled"], "nothing cut yet"
    # Exact times, typed.
    app.a11y_focus("Start", role="text")
    app.press("ctrl+a")
    app.type_text("0:00.5")
    app.press("Tab")
    app.a11y_focus("End", role="text")
    app.press("ctrl+a")
    app.type_text("2")
    app.press("Tab")
    wait_for(lambda: "0:01.50 selected" in app.a11y_names(), "a second and a half kept")
    app.screenshot(OUT / "trim-light.png")
    app.a11y_click("Trim", role="button", within="Trim")
    out = folder / "trip (trimmed).mp4"
    wait_for(lambda: out.exists(), "the trimmed video", timeout=60)
    assert abs(media_length(out) - 1.5) < 0.15, media_length(out)
    assert abs(media_length(folder / "trip.mp4") - length) < 0.01, "the original stays"


def test_PV5_10_speed_makes_a_slower_copy_named_for_its_speed(app, home):
    folder = home / "Videos" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "holiday-video.mp4", folder / "trip.mp4")
    length = media_length(folder / "trip.mp4")
    open_with_selection(app, folder, "trip.mp4")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Change Speed", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("2× (double speed)", role="radio button"), "the Speed window")
    app.a11y_click("0.5× (half speed)", role="radio button")
    app.a11y_click("Speed", role="button", within="Change Speed")
    out = folder / "trip (speed 0.5x).mp4"
    wait_for(lambda: out.exists(), "the slower copy", timeout=60)
    assert abs(media_length(out) - 2 * length) < 0.2, media_length(out)


def has_sound(video) -> bool:
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a",
                          "-show_entries", "stream=codec_type", "-of", "csv=p=0", str(video)],
                         capture_output=True, text=True, check=True)
    return out.stdout.strip() != ""


def test_PV5_11_remove_sound_in_one_step(app, home):
    folder = home / "Videos" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    film = folder / "talk.mp4"
    # The fixture videos are silent; this one has a tone.
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y",
                    "-f", "lavfi", "-i", "testsrc2=size=320x240:rate=25:duration=1",
                    "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
                    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
                    "-c:a", "aac", str(film)], check=True)
    assert has_sound(film)
    open_with_selection(app, folder, "talk.mp4")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Remove Sound", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Mute", role="button", within="Remove Sound"), "the Remove Sound window")
    app.a11y_click("Mute", role="button", within="Remove Sound")
    out = folder / "talk (muted).mp4"
    wait_for(lambda: out.exists(), "the silent copy", timeout=30)
    assert not has_sound(out)
    assert has_sound(film), "the original keeps its sound"


def test_PV5_12_save_two_frames_into_a_folder(app, home):
    folder = home / "Videos" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "holiday-video.mp4", folder / "trip.mp4")
    open_with_selection(app, folder, "trip.mp4")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Save Frames", role="menu item", within=TOOLS)
    wait_for(lambda: "No frames chosen yet." in app.a11y_names(), "the scrubber", timeout=30)
    # The first frame, then one a second on, by keyboard.
    app.a11y_click("Add Frame", role="button")
    wait_for(lambda: "1 frame chosen." in app.a11y_names(), "one frame")
    app.a11y_focus("Position")
    for _ in range(10):
        app.press("Right")
    wait_for(lambda: app.locate("Position")["description"] == "0:01.00", "a second on")
    app.press("space")
    wait_for(lambda: "2 frames chosen." in app.a11y_names(), "two frames")
    assert app.locate("Remove frame at 0:01.00", role="button")
    app.screenshot(OUT / "frames-light.png")
    app.a11y_click("Save", role="button", within="Save Frames")
    out = folder / "trip (snapshots)"
    wait_for(lambda: out.is_dir() and len(list(out.iterdir())) == 2, "two pictures", timeout=60)
    assert sorted(p.name for p in out.iterdir()) == ["01 at 0m00.00s.png", "02 at 0m01.00s.png"]


def test_PV5_13_split_into_equal_clips_and_drop_one(app, home):
    folder = home / "Videos" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "holiday-video.mp4", folder / "trip.mp4")
    length = media_length(folder / "trip.mp4")
    open_with_selection(app, folder, "trip.mp4")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Split Video", role="menu item", within=TOOLS)
    wait_for(lambda: "No split points yet." in app.a11y_names(), "the Split window", timeout=30)
    assert not app.locate("Split", role="button", within="Split Video")["enabled"]
    # Three equal clips, then the middle one goes.
    app.a11y_focus("Equal clips", role="spin button")
    app.press("Up")
    app.a11y_click("Set equal clips", role="button")
    wait_for(lambda: "3 of 3 parts kept." in app.a11y_names(), "three parts")
    app.a11y_click("Remove part 2", role="button")
    wait_for(lambda: "2 of 3 parts kept." in app.a11y_names(), "the middle removed")
    app.screenshot(OUT / "split-light.png")
    app.a11y_click("Split", role="button", within="Split Video")
    out = folder / "trip (clips)"
    wait_for(lambda: out.is_dir() and len(list(out.iterdir())) == 2, "two clips", timeout=60)
    for clip in out.iterdir():
        assert abs(media_length(clip) - length / 3) < 0.2, (clip.name, media_length(clip))


def test_PV5_14_join_two_videos_in_the_chosen_order(app, home):
    folder = home / "Videos" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copy(MEDIA / "holiday-video.mp4", folder / "a-beach.mp4")
    shutil.copy(MEDIA / "screencast-april.webm", folder / "b-screen.webm")
    total = media_length(folder / "a-beach.mp4") + media_length(folder / "b-screen.webm")
    app.open_folder(folder)
    wait_for(lambda: {"a-beach.mp4", "b-screen.webm"} <= set(app.folder()["items"]), "both listed")
    # One video alone is not offered Join.
    app.select("a-beach.mp4")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    assert not app.locate("Join Videos", role="menu item", within=TOOLS)
    app.press("Escape")
    wait_for(lambda: TOOLS not in app.a11y_names(), "the wheel closed")
    app.select("a-beach.mp4", "b-screen.webm")
    wait_for(lambda: len(app.folder()["selection"]) == 2, "both selected")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Join Videos", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Move b-screen.webm up", role="button"), "the order list")
    # The screencast first: it then names the result and sets the size.
    app.a11y_click("Move b-screen.webm up", role="button")
    wait_for(lambda: "1. b-screen.webm" in app.a11y_names(), "the new order")
    app.a11y_click("Join", role="button", within="Join Videos")
    out = folder / "b-screen (joined).webm"
    wait_for(lambda: out.exists(), "the joined video", timeout=120)
    assert abs(media_length(out) - total) < 0.3, (media_length(out), total)
    assert video_size(out) == video_size(folder / "b-screen.webm")


def loudness(sound) -> float:
    out = subprocess.run(["ffmpeg", "-nostdin", "-hide_banner", "-nostats", "-i", str(sound),
                          "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True)
    summary = out.stderr.rsplit("Summary:", 1)[-1]
    line = next(l for l in summary.splitlines() if l.strip().startswith("I:"))
    return float(line.split()[1])


def test_PV5_15_normalize_a_quiet_recording(app, home):
    folder = home / "Music" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    quiet = folder / "interview.flac"
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-f", "lavfi",
                    "-i", "sine=frequency=440:duration=3:sample_rate=44100,volume=0.02",
                    str(quiet)], check=True)
    open_with_selection(app, folder, "interview.flac")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Normalize Volume", role="menu item", within=TOOLS)
    # The targets, each a number with its unit.
    wait_for(lambda: app.locate("Target loudness", role="spin button"), "the Normalize window")
    assert app.locate("True peak", role="spin button")
    app.a11y_click("Normalize", role="button", within="Normalize Volume")
    out = folder / "interview (normalized).flac"
    wait_for(lambda: out.exists(), "the normalized copy", timeout=60)
    assert abs(loudness(out) + 16) < 1.5, loudness(out)


def channel_count(sound) -> int:
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
                          "stream=channels", "-of", "csv=p=0", str(sound)],
                         capture_output=True, text=True, check=True)
    return int(out.stdout.strip())


def test_PV5_16_make_a_stereo_recording_mono(app, home):
    folder = home / "Music" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    talk = folder / "talk.mp3"
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-f", "lavfi",
                    "-i", "sine=frequency=440:duration=1", "-ac", "2", str(talk)], check=True)
    open_with_selection(app, folder, "talk.mp3")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Audio Channels", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Mono", role="radio button"), "the Channels window")
    assert app.locate("Left volume", role="spin button")
    app.a11y_click("Channels", role="button", within="Audio Channels")
    out = folder / "talk (mono).mp3"
    wait_for(lambda: out.exists(), "the mono copy", timeout=30)
    assert channel_count(out) == 1


def peak_between(sound, start, end) -> float:
    out = subprocess.run(["ffmpeg", "-nostdin", "-hide_banner", "-nostats", "-ss", str(start),
                          "-to", str(end), "-i", str(sound), "-af", "volumedetect", "-f", "null", "-"],
                         capture_output=True, text=True)
    for line in out.stderr.splitlines():
        if "max_volume:" in line:
            return float(line.split("max_volume:")[1].split()[0])
    return -91.0


def test_PV5_17_bleep_the_first_second(app, home):
    folder = home / "Music" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    talk = folder / "call.wav"
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-f", "lavfi",
                    "-i", "anullsrc=r=44100:cl=mono:d=3", str(talk)], check=True)
    open_with_selection(app, folder, "call.wav")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Bleep Audio", role="menu item", within=TOOLS)
    wait_for(lambda: "No bleeps yet. Drag across the sound to add one." in app.a11y_names(),
             "the bleep lane", timeout=30)
    assert not app.locate("Bleep", role="button", within="Bleep Audio")["enabled"]
    app.a11y_click("Add a one-second bleep at the position", role="button")
    wait_for(lambda: "1 bleep." in app.a11y_names(), "one bleep")
    assert app.locate("Remove bleep 0:00.00–0:01.00", role="button")
    app.a11y_click("Bleep", role="button", within="Bleep Audio")
    out = folder / "call (bleeped).wav"
    wait_for(lambda: out.exists(), "the bleeped copy", timeout=30)
    assert peak_between(out, 0.2, 0.8) > -15, "a tone in the first second"
    assert peak_between(out, 1.5, 2.5) < -80, "silence after"


def test_PV5_18_audio_visualizer_makes_a_portrait_video(app, home):
    folder = home / "Music" / "tools"
    folder.mkdir(parents=True, exist_ok=True)
    song = folder / "song.mp3"
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-y", "-f", "lavfi",
                    "-i", "sine=frequency=440:duration=2", str(song)], check=True)
    open_with_selection(app, folder, "song.mp3")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Audio Visualizer", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Portrait 9:16", role="radio button"), "the Visualizer window")
    app.a11y_click("Portrait 9:16", role="radio button")
    app.a11y_click("Make Video", role="button", within="Audio Visualizer")
    out = folder / "song (visualizer).mp4"
    wait_for(lambda: out.exists(), "the video", timeout=120)
    assert video_size(out) == (1080, 1920)
    assert has_sound(out)


def test_PV5_19_create_a_pdf_from_two_pictures(app, home):
    folder = picture(home, "a-mountains.jpg")
    shutil.copy(MEDIA / "logo-final.png", folder / "b-logo.png")
    app.open_folder(folder)
    wait_for(lambda: {"a-mountains.jpg", "b-logo.png"} <= set(app.folder()["items"]), "both listed")
    app.select("a-mountains.jpg", "b-logo.png")
    wait_for(lambda: len(app.folder()["selection"]) == 2, "both selected")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Create PDF", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Move b-logo.png up", role="button"), "the page order")
    assert app.locate("A4", role="radio button")
    app.a11y_click("Create", role="button", within="Create PDF")
    out = folder / "a-mountains (pictures).pdf"
    wait_for(lambda: out.exists(), "the PDF", timeout=60)
    data = out.read_bytes()
    assert data.startswith(b"%PDF-") and b"/Count 2" in data


def test_PV5_20_make_a_collage_of_two_pictures_with_wide_gaps(app, home):
    folder = picture(home, "a-mountains.jpg")
    shutil.copy(MEDIA / "logo-final.png", folder / "b-logo.png")
    app.open_folder(folder)
    wait_for(lambda: {"a-mountains.jpg", "b-logo.png"} <= set(app.folder()["items"]), "both listed")
    app.select("a-mountains.jpg", "b-logo.png")
    wait_for(lambda: len(app.folder()["selection"]) == 2, "both selected")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Make Collage", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Move b-logo.png up", role="button"), "the picture order")
    app.a11y_click("Wide", role="radio button", within="Make Collage")
    app.a11y_click("Make", role="button", within="Make Collage")
    out = folder / "a-mountains (collage).jpg"
    wait_for(lambda: out.exists(), "the collage", timeout=60)
    # Two 800-pixel squares side by side, with a 48-pixel gap and border.
    wait_for(lambda: size_of(out) == (1744, 896), "a two-across grid with wide gaps")


def linear_dng(path, w=96, h=64):
    """A small linear DNG, as a camera or raw converter writes one: a 16-bit
    RGB gradient, dark on the left and bright on the right."""
    import struct
    pixels = b"".join(struct.pack("<HHH", x * 60000 // w, y * 60000 // h, 30000)
                      for y in range(h) for x in range(w))
    model = b"Pivot Test\0"
    identity = b"".join(struct.pack("<ii", n, 1) for n in (1, 0, 0, 0, 1, 0, 0, 0, 1))
    entries = [  # tag, type, count, value bytes
        (254, 4, 1, struct.pack("<I", 0)), (256, 4, 1, struct.pack("<I", w)),
        (257, 4, 1, struct.pack("<I", h)), (258, 3, 3, struct.pack("<HHH", 16, 16, 16)),
        (259, 3, 1, struct.pack("<H", 1)), (262, 3, 1, struct.pack("<H", 34892)),
        (271, 2, 6, b"Pivot\0"), (272, 2, len(model), model),
        (273, 4, 1, b"STRP"), (274, 3, 1, struct.pack("<H", 1)),
        (277, 3, 1, struct.pack("<H", 3)), (278, 4, 1, struct.pack("<I", h)),
        (279, 4, 1, struct.pack("<I", len(pixels))), (284, 3, 1, struct.pack("<H", 1)),
        (50706, 1, 4, bytes([1, 4, 0, 0])), (50708, 2, len(model), model),
        (50721, 10, 9, identity), (50778, 3, 1, struct.pack("<H", 21)),
    ]
    ifd_end = 8 + 2 + 12 * len(entries) + 4
    extra, fields = b"", []
    for _, _, _, value in entries:
        if len(value) <= 4:
            fields.append(value.ljust(4, b"\0"))
        else:
            fields.append(struct.pack("<I", ifd_end + len(extra)))
            extra += value + (b"\0" if len(value) % 2 else b"")
    strip = struct.pack("<I", ifd_end + len(extra))
    out = b"II*\0" + struct.pack("<IH", 8, len(entries))
    for (tag, kind, count, value), field in zip(entries, fields):
        out += struct.pack("<HHI", tag, kind, count) + (strip if value == b"STRP" else field)
    path.write_bytes(out + struct.pack("<I", 0) + extra + pixels)


def test_PV5_21_a_camera_raw_picture_converts_to_jpeg(app, home):
    folder = home / "Pictures" / "raw"
    folder.mkdir(parents=True, exist_ok=True)
    linear_dng(folder / "beach.dng")
    open_with_selection(app, folder, "beach.dng")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to JPEG" in app.a11y_names(), "the wheel of picture formats",
             timeout=15)
    app.a11y_click("Convert to JPEG", role="menu item", within="Convert and edit")
    out = folder / "beach.jpg"
    wait_for(lambda: out.exists(), "the JPEG", timeout=30)
    assert size_of(out) == (96, 64)
    assert (folder / "beach.dng").exists(), "the original stays"


def test_PV5_22_another_program_runs_a_tool_and_its_window_opens_set_as_asked(app, home):
    """Pivot1 Run with interactive (the default) opens the tool's window
    with the options the program asked for. The call answers with the job
    the person starts, or "/" when they close the window."""
    import threading
    from test_pv3_pivot import BUS, PIVOT, PIVOT1
    folder = picture(home)
    width, height = size_of(folder / "holiday.jpg")
    uri = (folder / "holiday.jpg").as_uri()

    def run(options):
        answer = {}

        def call():
            v = app.bus.call_sync(
                BUS, PIVOT, PIVOT1, "Run",
                GLib.Variant("(sasa{sv})", ("tool:resize", [uri],
                                           {"options": GLib.Variant("s", json.dumps(options))})),
                GLib.VariantType("(o)"), 0, 60000, None)
            answer["job"] = v.unpack()[0]
        threading.Thread(target=call, daemon=True).start()
        return answer

    answer = run({"by": "percent", "percent": 25})
    wait_for(lambda: app.locate("Percentage", role="spin button"), "Resize's window, set by percentage")
    assert "job" not in answer, "the call waits for the person"
    app.a11y_click("Resize", role="button", within="Resize")
    out = folder / "holiday (resized).jpg"
    wait_for(lambda: out.exists(), "the resized copy", timeout=30)
    assert size_of(out) == (round(width / 4), round(height / 4))
    wait_for(lambda: answer.get("job", "/") != "/", "the job the person started")
    app.a11y_click("Done", role="button", within="Resize")
    wait_for(lambda: not app.locate("Percentage", role="spin button"), "the window to close")

    answer = run({"by": "percent", "percent": 10})
    wait_for(lambda: app.locate("Percentage", role="spin button"), "Resize's window again")
    app.press("Escape")
    wait_for(lambda: answer.get("job") == "/", "closing to answer no job")


def text_pdf(path, pages):
    """A PDF of `pages` pages, each saying its number."""
    objects = ["<< /Type /Catalog /Pages 2 0 R >>",
               "<< /Type /Pages /Kids [%s] /Count %d >>"
               % (" ".join(f"{4 + 2 * i} 0 R" for i in range(pages)), pages),
               "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    for i in range(pages):
        draw = f"BT /F1 48 Tf 72 400 Td (Page {i + 1}) Tj ET"
        objects.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] "
                       f"/Resources << /Font << /F1 3 0 R >> >> /Contents {5 + 2 * i} 0 R >>")
        objects.append(f"<< /Length {len(draw)} >>\nstream\n{draw}\nendstream")
    out, offsets = b"%PDF-1.4\n", []
    for n, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += f"{n} 0 obj\n{body}\nendobj\n".encode()
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    out += b"".join(f"{o:010} 00000 n \n".encode() for o in offsets)
    out += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    path.write_bytes(out)


def pdf_pages(path) -> int:
    info = subprocess.run(["pdfinfo", str(path)], capture_output=True, text=True, check=True)
    return int(next(l for l in info.stdout.splitlines() if l.startswith("Pages:")).split()[1])


def pdf_text(path) -> str:
    return subprocess.run(["pdftotext", str(path), "-"], capture_output=True, text=True,
                          check=True).stdout


def test_PV6_01_merge_two_pdfs_in_the_chosen_order(app, home):
    folder = home / "Documents" / "merge"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "a-cover.pdf", 1)
    text_pdf(folder / "b-body.pdf", 3)
    app.open_folder(folder)
    wait_for(lambda: {"a-cover.pdf", "b-body.pdf"} <= set(app.folder()["items"]), "both listed")
    app.select("a-cover.pdf", "b-body.pdf")
    wait_for(lambda: len(app.folder()["selection"]) == 2, "both selected")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Merge PDFs", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Move b-body.pdf up", role="button"), "the order")
    app.a11y_click("Move b-body.pdf up", role="button")
    app.a11y_click("Merge", role="button", within="Merge PDFs")
    out = folder / "b-body (merged).pdf"
    wait_for(lambda: out.exists(), "the merged PDF", timeout=60)
    assert pdf_pages(out) == 4
    text = pdf_text(out)
    # The body first now, the cover last.
    assert text.index("Page 3") < text.rindex("Page 1"), text


def test_PV6_02_split_a_pdf_every_two_pages(app, home):
    folder = home / "Documents" / "split"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "report.pdf", 5)
    open_with_selection(app, folder, "report.pdf")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Split PDF", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Every few pages", role="radio button"), "Split PDF's window")
    app.a11y_click("Every few pages", role="radio button")
    wait_for(lambda: app.locate("Pages in each", role="spin button"), "the page count")
    app.a11y_click("Split", role="button", within="Split PDF")
    parts = folder / "report (pages)"
    wait_for(lambda: parts.is_dir() and len(list(parts.iterdir())) == 3, "three parts", timeout=60)
    assert sorted(pdf_pages(p) for p in parts.iterdir()) == [1, 2, 2]


def test_PV6_03_a_pdf_converts_to_its_text(app, home):
    folder = home / "Documents" / "text"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "letter.pdf", 2)
    open_with_selection(app, folder, "letter.pdf")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to Text" in app.a11y_names(), "the wheel for a PDF", timeout=15)
    app.a11y_click("Convert to Text", role="menu item", within="Convert and edit")
    out = folder / "letter.txt"
    wait_for(lambda: out.exists(), "the text", timeout=30)
    assert [p.strip() for p in out.read_text().split("\f") if p.strip()] == ["Page 1", "Page 2"]


def test_PV6_04_save_a_pdf_as_pdf_a(app, home):
    folder = home / "Documents" / "archive"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "contract.pdf", 2)
    open_with_selection(app, folder, "contract.pdf")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Save as PDF/A", role="menu item", within=TOOLS)
    app.a11y_click("Save", role="button", within="Save as PDF/A")
    out = folder / "contract (PDF-A).pdf"
    wait_for(lambda: out.exists(), "the PDF/A copy", timeout=60)
    assert pdf_pages(out) == 2
    assert b"pdfaid:part='2'" in out.read_bytes() or b"<pdfaid:part>2<" in out.read_bytes()
    assert pdf_text(out).split() == ["Page", "1", "Page", "2"], "the text stays text"


def test_PV6_05_markdown_converts_to_a_word_document(app, home):
    folder = home / "Documents" / "notes"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "trip.md").write_text("# Packing\n\nTake **boots**.\n\n- Tent\n- Stove\n")
    open_with_selection(app, folder, "trip.md")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to DOCX" in app.a11y_names(), "the wheel of document formats",
             timeout=15)
    assert "Convert to EPUB" in app.a11y_names()
    app.a11y_click("Convert to DOCX", role="menu item", within="Convert and edit")
    out = folder / "trip.docx"
    wait_for(lambda: out.exists(), "the Word document", timeout=60)
    import zipfile
    with zipfile.ZipFile(out) as z:
        body = z.read("word/document.xml").decode()
    assert "Packing" in body and "Stove" in body and "Heading1" in body


def test_PV6_06_an_office_document_converts_to_pdf_and_a_sheet_to_excel(app, home):
    folder = home / "Documents" / "office"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "letter.rtf").write_text(
        "{\\rtf1\\ansi{\\fonttbl{\\f0 Helvetica;}}\\f0\\fs24 Quarterly report\\par Sales rose.\\par}")
    (folder / "cities.csv").write_text("city,people\nParis,2102650\nLyon,522250\n")
    open_with_selection(app, folder, "letter.rtf")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to PDF" in app.a11y_names(), "the wheel for a letter", timeout=15)
    app.a11y_click("Convert to PDF", role="menu item", within="Convert and edit")
    out = folder / "letter.pdf"
    wait_for(lambda: out.exists(), "the PDF", timeout=90)
    assert "Quarterly report" in pdf_text(out)

    app.select("cities.csv")
    wait_for(lambda: app.folder()["selection"] == ["cities.csv"], "the sheet selected")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to XLSX" in app.a11y_names(), "the wheel for a sheet", timeout=15)
    assert "Convert to TSV" in app.a11y_names()
    app.a11y_click("Convert to XLSX", role="menu item", within="Convert and edit")
    sheet = folder / "cities.xlsx"
    wait_for(lambda: sheet.exists(), "the Excel file", timeout=90)
    import zipfile
    with zipfile.ZipFile(sheet) as z:
        assert any(n.startswith("xl/worksheets/") for n in z.namelist())


def test_PV6_07_a_pdf_converts_to_markdown_and_to_word(app, home):
    folder = home / "Documents" / "pdf-markdown"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "minutes.pdf", 2)
    open_with_selection(app, folder, "minutes.pdf")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to Markdown" in app.a11y_names(), "the wheel for a PDF", timeout=15)
    app.a11y_click("Convert to Markdown", role="menu item", within="Convert and edit")
    out = folder / "minutes.md"
    wait_for(lambda: out.exists(), "the Markdown", timeout=30)
    assert out.read_text() == "Page 1\n\nPage 2\n"
    # Steward selects what a conversion made once it hears the job finished,
    # which can be after the file appears; wait for that, then choose the PDF.
    wait_for(lambda: app.folder()["selection"] not in ([], ["minutes.pdf"]), "the Markdown selected")
    app.select("minutes.pdf")
    wait_for(lambda: app.folder()["selection"] == ["minutes.pdf"], "the PDF selected again")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to DOCX" in app.a11y_names(), "the wheel again", timeout=15)
    app.a11y_click("Convert to DOCX", role="menu item", within="Convert and edit")
    word = folder / "minutes.docx"
    wait_for(lambda: word.exists(), "the Word document", timeout=60)
    import zipfile
    with zipfile.ZipFile(word) as z:
        assert "Page 2" in z.read("word/document.xml").decode()


def test_PV6_08_recognize_the_text_in_a_scan(app, home):
    folder = home / "Pictures" / "scans"
    folder.mkdir(parents=True, exist_ok=True)
    ink, paper = folder / "ink.v", folder / "paper.v"
    for args in (["text", str(ink), "Invoice number 4521", "--dpi", "300", "--font", "sans 14"],
                 ["invert", str(ink), str(paper)],
                 ["embed", str(paper), str(folder / "receipt.png"), "60", "60", "1400", "300",
                  "--extend", "white"]):
        subprocess.run(["vips", *args], check=True)
    ink.unlink()
    paper.unlink()
    open_with_selection(app, folder, "receipt.png")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Recognize Text", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Text only", role="radio button"), "Recognize Text's window")
    assert app.locate("English", role="radio button")
    app.a11y_click("Text only", role="radio button")
    app.a11y_click("Recognize", role="button", within="Recognize Text")
    out = folder / "receipt (text).txt"
    wait_for(lambda: out.exists(), "the text", timeout=60)
    assert "Invoice number 4521" in out.read_text()


def test_PV6_09_a_pdf_to_svg_drawings_and_to_html_from_more(app, home):
    """A PDF has more targets than the wheel's eight petals: the last opens
    a list of the rest."""
    folder = home / "Documents" / "drawings"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "plan.pdf", 2)
    open_with_selection(app, folder, "plan.pdf")
    app.action("win.pivot-convert")
    wait_for(lambda: "Convert to SVG" in app.a11y_names(), "the wheel for a PDF", timeout=15)
    app.a11y_click("Convert to SVG", role="menu item", within="Convert and edit")
    pages = folder / "plan"
    wait_for(lambda: pages.is_dir() and len(list(pages.iterdir())) == 2, "two drawings",
             timeout=30)
    assert all(p.read_text().lstrip().startswith("<?xml") for p in pages.iterdir())

    # Steward selects the drawings it made once it hears the job finished,
    # which can be after they appear; wait for that, then choose the PDF again.
    wait_for(lambda: app.folder()["selection"] not in ([], ["plan.pdf"]), "the drawings selected")
    app.select("plan.pdf")
    wait_for(lambda: app.folder()["selection"] == ["plan.pdf"], "the PDF selected again")
    app.action("win.pivot-convert")
    wait_for(lambda: "More choices" in app.a11y_names(), "the More petal", timeout=15)
    app.a11y_click("More choices", role="menu item", within="Convert and edit")
    wait_for(lambda: app.locate("Convert to HTML", role="menu item"), "the rest, in a list")
    app.a11y_click("Convert to HTML", role="menu item")
    out = folder / "plan.html"
    wait_for(lambda: out.exists(), "the HTML", timeout=60)
    assert "Page 2" in out.read_text()


def pdf_turns(path) -> list:
    info = subprocess.run(["pdfinfo", "-f", "1", "-l", "100", str(path)], capture_output=True,
                          text=True, check=True)
    return [int(l.rsplit("rot:", 1)[1]) for l in info.stdout.splitlines()
            if l.startswith("Page ") and "rot:" in l]


def test_PV6_10_organize_a_pdfs_pages_in_a_grid(app, home):
    folder = home / "Documents" / "organize"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "scan.pdf", 4)
    open_with_selection(app, folder, "scan.pdf")
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    app.a11y_click("Organize Pages", role="menu item", within=TOOLS)
    wait_for(lambda: app.locate("Page 4", role="list item"), "the pages", timeout=30)
    # Nothing changed yet: nothing to run.
    assert not app.locate("Organize", role="button", within="Organize Pages")["enabled"]
    app.a11y_click("Remove page 2", role="button")
    wait_for(lambda: app.locate("Page 2, removed", role="list item"), "page 2 removed")
    app.a11y_click("Turn page 3 right", role="button")
    wait_for(lambda: app.locate("Page 3, turned 90°", role="list item"), "page 3 turned")
    app.a11y_click("Move page 4 earlier", role="button")
    app.a11y_click("Organize", role="button", within="Organize Pages")
    out = folder / "scan (organized).pdf"
    wait_for(lambda: out.exists(), "the organized PDF", timeout=60)
    assert pdf_pages(out) == 3
    pages = [p.strip() for p in pdf_text(out).split("\f") if p.strip()]
    # Page 4 moved before page 3 (with removed page 2 still between them in the grid).
    assert pages == ["Page 1", "Page 4", "Page 3"], pages
    assert pdf_turns(out) == [0, 0, 90]


def pixel(picture, x, y) -> list:
    out = subprocess.run(["vips", "getpoint", str(picture), str(x), str(y)],
                         capture_output=True, text=True, check=True)
    return [float(v) for v in out.stdout.split()]


def open_tool(app, label):
    """A tool from the tools wheel, from its More list when the petals are full."""
    app.action("win.pivot-tools")
    wait_for(lambda: TOOLS in app.a11y_names(), "the tools wheel")
    if not app.locate(label, role="menu item", within=TOOLS):
        app.a11y_click("More choices", role="menu item", within=TOOLS)
        wait_for(lambda: app.locate(label, role="menu item"), f"{label} in the list")
        app.a11y_click(label, role="menu item")
    else:
        app.a11y_click(label, role="menu item", within=TOOLS)


def test_PV7_01_redact_covers_a_part_added_by_button_and_one_drawn_by_mouse(app, home):
    folder = picture(home)
    width, height = size_of(folder / "holiday.jpg")
    open_with_selection(app, folder, "holiday.jpg")
    open_tool(app, "Redact")
    frame = wait_for(lambda: app.locate("Picture to redact"), "the picture", timeout=20)
    # Nothing marked: nothing to run, and no blur anywhere in the window.
    assert not app.locate("Redact", role="button", within="Redact")["enabled"]
    assert not [n for n in app.a11y_names() if "blur" in n.lower() and "not offered" not in n.lower()]
    app.a11y_click("Add Part", role="button")
    wait_for(lambda: app.locate("Part 1 to cover"), "the first part")
    # The second part, drawn across the picture's top left.
    x, y, w, h = frame["extents"]
    app.drag_at(x + w * 0.05, y + h * 0.05, x + w * 0.25, y + h * 0.3)
    wait_for(lambda: app.locate("Part 2 to cover"), "the drawn part")
    app.a11y_click("Redact", role="button", within="Redact")
    out = folder / "holiday (redacted).jpg"
    wait_for(lambda: out.exists(), "the redacted copy", timeout=30)
    assert size_of(out) == (width, height)
    # Both parts black (JPEG keeps black within a step or two).
    for fx, fy in [(0.5, 0.5), (0.36, 0.36), (0.64, 0.64), (0.15, 0.17)]:
        px = pixel(out, int(width * fx), int(height * fy))
        assert max(px) <= 6, ((fx, fy), px)
    # Outside them, the picture as it was.
    before = pixel(folder / "holiday.jpg", int(width * 0.9), int(height * 0.9))
    after = pixel(out, int(width * 0.9), int(height * 0.9))
    assert all(abs(a - b) <= 12 for a, b in zip(before, after)), (before, after)


def test_PV7_02_redact_a_pdf_page_so_no_text_is_left_under_the_part(app, home):
    folder = home / "Documents" / "redact"
    folder.mkdir(parents=True, exist_ok=True)
    text_pdf(folder / "statement.pdf", 3)
    open_with_selection(app, folder, "statement.pdf")
    open_tool(app, "Redact")
    wait_for(lambda: "Page 1 of 3" in app.a11y_names(), "the first page", timeout=30)
    app.a11y_click("Next page", role="button")
    wait_for(lambda: "Page 2 of 3" in app.a11y_names(), "the second page")
    frame = wait_for(lambda: app.locate("Picture to redact"), "the page", timeout=20)
    # "Page 2" is printed about halfway down, on the left.
    x, y, w, h = frame["extents"]
    app.drag_at(x + w * 0.05, y + h * 0.38, x + w * 0.7, y + h * 0.6)
    wait_for(lambda: app.locate("Remove Part 1 (page 2)", role="button"), "the part, on page 2")
    app.a11y_click("Redact", role="button", within="Redact")
    out = folder / "statement (redacted).pdf"
    wait_for(lambda: out.exists(), "the redacted PDF", timeout=60)
    assert pdf_pages(out) == 3
    pages = pdf_text(out).split("\f")
    assert pages[0].strip() == "Page 1" and pages[2].strip() == "Page 3", pages
    assert pages[1].strip() == "", "no text is left on the redacted page"
