# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Reads and acts on an app's accessibility tree over AT-SPI.

Run as a separate process with the test session's environment, because the
AT-SPI library binds to one session bus per process.

    atspi_tool.py PID dump                       JSON tree of the app's accessibles
    atspi_tool.py PID part PATHS                 (for dump) the subtrees at PATHS, a JSON
                                                 list of child-index paths from the app
    atspi_tool.py PID click NAME [ROLE] [WITHIN] perform the default action on a node
    atspi_tool.py PID focus NAME [ROLE] [WITHIN] give a node keyboard focus
    atspi_tool.py PID windows                    JSON list of the top-level windows:
                                                 name, role and whether it is active
    atspi_tool.py PID watch-focus                prints "ready", then one JSON line
                                                 (name, role) each time a node of the
                                                 app gains focus, as Orca hears it

ROLE is an AT-SPI role name such as "button" (empty string for any); see ROLE_ALIASES.
WITHIN limits the search to the subtree of the first showing node with that
name, for when the same name appears more than once (e.g. two "Close" buttons).
"""

import json
import os
import subprocess
import sys
import time
from collections import deque

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib  # noqa: E402

PREFERRED_ACTIONS = ("click", "activate", "press", "toggle")
CHECKABLE = {"check box", "toggle button", "switch", "check menu item"}
TIMEOUT = 10.0

# AT-SPI renamed some roles between releases (Ubuntu 24.04 reports "push
# button" and "panel"; 26.10 reports "button" and "grouping"). Tests use the
# short names; both spellings match.
ROLE_ALIASES = {"push button": "button", "grouping": "panel"}


def role_of(node) -> str:
    role = node.get_role_name()
    return ROLE_ALIASES.get(role, role)


def family(pid: int) -> set[int]:
    """`pid` and every process below it. Run from a Flatpak, the app is a
    child of `flatpak run` (through bwrap), and its accessibility bus goes
    through Flatpak's proxy, another child: the bus reports one of those."""
    children: dict[int, list[int]] = {}
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            with open(f"/proc/{entry}/stat") as handle:
                # The name, in brackets, may hold spaces; the parent follows it.
                parent = int(handle.read().rsplit(")", 1)[1].split()[1])
        except (OSError, IndexError, ValueError):
            continue
        children.setdefault(parent, []).append(int(entry))
    found, todo = {pid}, [pid]
    while todo:
        for child in children.get(todo.pop(), []):
            if child not in found:
                found.add(child)
                todo.append(child)
    return found


def find_app(pid: int):
    deadline = time.monotonic() + TIMEOUT
    while True:
        desktop = Atspi.get_desktop(0)
        ours = family(pid)
        for index in range(desktop.get_child_count()):
            app = desktop.get_child_at_index(index)
            try:
                if app is not None and app.get_process_id() in ours:
                    return app
            except Exception:  # noqa: BLE001 - app may be going away
                continue
        # Under Flatpak the bus may report a process outside the launcher's
        # family (the D-Bus proxy runs in a sandbox of its own). The Flatpak
        # lane runs one Steward at a time, so take the one named Steward.
        if os.environ.get("STEWARD_FLATPAK_FLAGS") is not None:
            named = [a for a in apps(desktop) if (a.get_name() or "").lower() == "steward"]
            if len(named) == 1:
                return named[0]
        if time.monotonic() > deadline:
            seen = ", ".join(f"{a.get_name()!r} pid {a.get_process_id()}" for a in apps(desktop))
            sys.exit(f"no accessible application with pid {pid} (seen: {seen or 'none'})")
        time.sleep(0.1)


def apps(desktop) -> list:
    found = []
    for index in range(desktop.get_child_count()):
        try:
            app = desktop.get_child_at_index(index)
            if app is not None:
                app.get_process_id()
                found.append(app)
        except Exception:  # noqa: BLE001 - app may be going away
            continue
    return found


def actions_of(node) -> list[str]:
    try:
        action = node.get_action_iface()
        if action is None:
            return []
        return [action.get_action_name(i) for i in range(action.get_n_actions())]
    except Exception:  # noqa: BLE001
        return []


def extents_of(node) -> list[int] | None:
    """[x, y, width, height] relative to the main window, or None. Qt counts
    WINDOW coordinates from the nearest dialog; on Wayland its SCREEN
    coordinates are the main window's (a client cannot know its position)."""
    try:
        component = node.get_component_iface()
        if component is None:
            return None
        box = component.get_extents(Atspi.CoordType.SCREEN)
        return [box.x, box.y, box.width, box.height]
    except Exception:  # noqa: BLE001
        return None


MAX_DEPTH = 60
# Helpers that share a dump (ATSPI_WORKERS, default 1: one walk). A busy
# app answers each call only between frames, and several helpers asking at
# once can be read faster; but every helper is a new Python process, which
# on a small CI runner loaded the machine more than it saved.
WORKERS = max(1, int(os.environ.get("ATSPI_WORKERS", "1")))


def describe(node, depth: int = 0) -> dict:
    children = []
    if depth < MAX_DEPTH:
        for index in range(node.get_child_count()):
            # A part can go while the tree is read (a row reused as the list
            # scrolls, a menu closing): it is left out, as it is gone.
            try:
                child = node.get_child_at_index(index)
                if child is not None:
                    children.append(describe(child, depth + 1))
            except GLib.Error as error:
                if "No such object path" not in str(error):
                    raise
    return described(node, children)


def described(node, children: list) -> dict:
    states = node.get_state_set()
    return {
        "role": role_of(node),
        "name": node.get_name() or "",
        "description": node.get_description() or "",
        "showing": states.contains(Atspi.StateType.SHOWING),
        "enabled": states.contains(Atspi.StateType.ENABLED),
        "active": states.contains(Atspi.StateType.ACTIVE),
        "focused": states.contains(Atspi.StateType.FOCUSED),
        "selected": states.contains(Atspi.StateType.SELECTED),
        "actions": actions_of(node),
        "extents": extents_of(node),
        "children": children,
    }


def node_at(app, path: list[int]):
    node = app
    for index in path:
        node = node.get_child_at_index(index)
    return node


def dump(pid: int, app) -> dict:
    """describe(app), with the subtrees shared out among WORKERS helpers.
    The same tree, in the same order, as one walk would give."""
    if WORKERS == 1:
        return describe(app)
    # Open the top of the tree until there is enough to share: (path, node).
    upper: list[tuple[list[int], object]] = []
    frontier: list[tuple[list[int], object]] = [([], app)]
    while len(frontier) < 4 * WORKERS:
        below = []
        for path, node in frontier:
            for index in range(node.get_child_count()):
                child = node.get_child_at_index(index)
                if child is not None:
                    below.append((path + [index], child))
        if not below:
            break
        upper += frontier
        frontier = below
    groups = [frontier[i::WORKERS] for i in range(WORKERS)]
    helpers = [subprocess.Popen([sys.executable, "-I", os.path.abspath(__file__), str(pid), "part",
                                 json.dumps([path for path, _ in group])], stdout=subprocess.PIPE)
               for group in groups if group]
    parts: dict[tuple[int, ...], dict] = {}
    for helper, group in zip(helpers, [g for g in groups if g]):
        out, _ = helper.communicate()
        if helper.returncode != 0:
            sys.exit("a dump helper failed")
        for (path, _), tree in zip(group, json.loads(out)):
            parts[tuple(path)] = tree
    # Put the top back together around the parts, children in order.
    built: dict[tuple[int, ...], dict] = dict(parts)
    for path, node in reversed(upper):
        key = tuple(path)
        children = [built[k] for k in sorted((k for k in built if len(k) == len(key) + 1 and k[:-1] == key),
                                             key=lambda k: k[-1])]
        built[key] = described(node, children)
    return built[()]


def find(node, name: str, role: str | None, need_action: bool = False):
    if (node.get_name() == name and (role is None or role_of(node) == ROLE_ALIASES.get(role, role))
            and node.get_state_set().contains(Atspi.StateType.SHOWING)
            and (not need_action or actions_of(node))):
        return node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            found = find(child, name, role, need_action)
            if found is not None:
                return found
    return None


def find_wide(node, name: str, role: str | None, need_action: bool = False):
    """As `find`, but breadth first, for a click: a popup or dialog and its
    buttons sit a few levels down, and a depth-first walk first visits every
    row of the main window, each answered only between frames. While a copy
    reports progress, one such walk took over 15 s (E2-07)."""
    queue = deque([node])
    while queue:
        node = queue.popleft()
        if (node.get_name() == name and (role is None or role_of(node) == ROLE_ALIASES.get(role, role))
                and node.get_state_set().contains(Atspi.StateType.SHOWING)
                and (not need_action or actions_of(node))):
            return node
        for index in range(node.get_child_count()):
            child = node.get_child_at_index(index)
            if child is not None:
                queue.append(child)
    return None


def locate(app, name: str, role: str | None, within: str | None) -> dict | None:
    """One control, found the way App.find_node finds it in a dump (showing,
    this name and role, with a size, inside the showing node named `within`)
    but without reading the whole tree: a window that is animating answers
    each call only between frames, and a full dump can then take a minute."""
    def walk(root, pick):
        # Breadth first: a dialog and its buttons sit a few levels down, while a
        # depth-first walk would first visit every row of the main window and
        # every moving part of an animation, each answered only between frames.
        queue = deque([root])
        while queue:
            node = queue.popleft()
            if node.get_state_set().contains(Atspi.StateType.SHOWING) and pick(node):
                return node
            for index in range(node.get_child_count()):
                child = node.get_child_at_index(index)
                if child is not None:
                    queue.append(child)
        return None

    scope = walk(app, lambda n: n.get_name() == within) if within else app
    if scope is None:
        return None
    aliases = {"push button": "button", "grouping": "panel"}

    def pick(node) -> bool:
        if node.get_name() != name:
            return False
        if role is not None and aliases.get(role_of(node), role_of(node)) != role:
            return False
        box = extents_of(node)
        return bool(box) and box[2] > 0

    node = walk(scope, pick)
    return described(node, []) if node is not None else None


def click(app, name: str, role: str | None, within: str | None) -> None:
    deadline = time.monotonic() + TIMEOUT
    while True:
        scope = find_wide(app, within, None) if within else app
        node = find_wide(scope, name, role, need_action=True) if scope is not None else None
        if node is not None:
            names = actions_of(node)
            if names:
                # Qt 6.4 names them "Press" and "Toggle"; newer Qt "press", "toggle".
                # A switch or check box is flipped by "toggle", as a screen
                # reader does: on Qt 6.10 (Ubuntu 26.04) its "press" leaves it
                # as it was.
                lower = [n.lower() for n in names]
                order = (("toggle",) + PREFERRED_ACTIONS) if role_of(node) in CHECKABLE else PREFERRED_ACTIONS
                index = next((lower.index(a) for a in order if a in lower), 0)
                node.get_action_iface().do_action(index)
                return
        if time.monotonic() > deadline:
            sys.exit(f"no showing node named {name!r}" + (f" with role {role!r}" if role else "")
                     + (f" inside {within!r}" if within else "") + " that has an action")
        time.sleep(0.1)


def focus(app, name: str, role: str | None, within: str | None) -> None:
    deadline = time.monotonic() + TIMEOUT
    while True:
        scope = find(app, within, None) if within else app
        node = find(scope, name, role) if scope is not None else None
        if node is not None:
            component = node.get_component_iface()
            if component is not None and component.grab_focus():
                return
        if time.monotonic() > deadline:
            sys.exit(f"could not focus {name!r}" + (f" inside {within!r}" if within else ""))
        time.sleep(0.1)


def watch_focus(pid: int) -> None:
    """Listens as a screen reader does: Orca and GNOME's Zoom follow the
    "object:state-changed:focused" event, not the tree's state."""
    pids = family(pid)

    def gained(event) -> None:
        if not event.detail1:
            return
        source = event.source
        try:
            if source is None or source.get_process_id() not in pids:
                return
            print(json.dumps({"name": source.get_name() or "", "role": role_of(source)}), flush=True)
        except GLib.Error:
            return

    listener = Atspi.EventListener.new(gained)
    listener.register("object:state-changed:focused")
    print("ready", flush=True)
    GLib.MainLoop().run()


def main() -> None:
    pid, command, *rest = sys.argv[1:]
    if command == "watch-focus":
        watch_focus(int(pid))
        return
    app = find_app(int(pid))
    if command == "dump":
        json.dump(dump(int(pid), app), sys.stdout)
    elif command == "part":
        json.dump([describe(node_at(app, path), len(path)) for path in json.loads(rest[0])], sys.stdout)
    elif command == "locate":
        role = rest[1] if len(rest) > 1 and rest[1] else None
        within = rest[2] if len(rest) > 2 and rest[2] else None
        json.dump(locate(app, rest[0], role, within), sys.stdout)
    elif command == "windows":
        json.dump([{"name": w.get_name() or "", "role": role_of(w),
                    "active": w.get_state_set().contains(Atspi.StateType.ACTIVE)}
                   for w in (app.get_child_at_index(i) for i in range(app.get_child_count()))
                   if w is not None], sys.stdout)
    elif command == "click":
        role = rest[1] if len(rest) > 1 and rest[1] else None
        within = rest[2] if len(rest) > 2 and rest[2] else None
        click(app, rest[0], role, within)
    elif command == "focus":
        role = rest[1] if len(rest) > 1 and rest[1] else None
        within = rest[2] if len(rest) > 2 and rest[2] else None
        focus(app, rest[0], role, within)
    else:
        sys.exit(f"unknown command {command}")


if __name__ == "__main__":
    main()
