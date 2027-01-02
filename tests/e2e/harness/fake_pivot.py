# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""A stand-in for a Pivot installed on its own (P14-T116): owns Pivot's bus
name on the test session bus and writes the files of each
org.freedesktop.Application.Open call to the file given as the only
argument, one line per call (the URIs, separated by spaces)."""

import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

XML = """
<node>
  <interface name="org.freedesktop.Application">
    <method name="Activate"><arg type="a{sv}" name="platform_data" direction="in"/></method>
    <method name="Open">
      <arg type="as" name="uris" direction="in"/>
      <arg type="s" name="hint" direction="in"/>
      <arg type="a{sv}" name="platform_data" direction="in"/>
    </method>
    <method name="ActivateAction">
      <arg type="s" name="action_name" direction="in"/>
      <arg type="av" name="parameter" direction="in"/>
      <arg type="a{sv}" name="platform_data" direction="in"/>
    </method>
  </interface>
</node>"""

LOG = sys.argv[1]


def on_call(connection, sender, path, interface, method, params, invocation):
    if method == "Open":
        with open(LOG, "a") as log:
            log.write(" ".join(params.unpack()[0]) + "\n")
    invocation.return_value(None)


def on_bus(connection, name):
    info = Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0]
    connection.register_object("/io/github/m_umair_khan_dev/pivot", info, on_call, None, None)


def on_name(connection, name):
    with open(LOG, "a") as log:
        log.write("READY\n")


Gio.bus_own_name(Gio.BusType.SESSION, "io.github.m_umair_khan_dev.pivot", Gio.BusNameOwnerFlags.NONE,
                 on_bus, on_name, None)
GLib.MainLoop().run()
