# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""The Qt the app runs on, for the few checks Qt itself decides."""

import glob
import re


def qt_version() -> tuple[int, int]:
    """(major, minor) of the Qt Quick library: (6, 4) on Ubuntu 24.04."""
    for path in glob.glob("/usr/lib/*/libQt6Quick.so.6.*"):
        found = re.search(r"\.so\.(\d+)\.(\d+)", path)
        if found:
            return int(found.group(1)), int(found.group(2))
    raise AssertionError("no Qt Quick library found")


def reports_disabled() -> bool:
    """Whether AT-SPI hears that a control is turned off. Qt 6.4 never says
    so for a QML item (QAccessibleQuickItem::state has no `disabled` until
    Qt 6.5), so there a test checks that the control does nothing instead."""
    return qt_version() >= (6, 5)
