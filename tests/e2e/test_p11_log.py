# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Phase 11: Steward keeps a log (P11-T20).

Each process writes ~/.local/state/steward/<process>.log, so a problem can
be understood after it happened. Report a Bug's Show Log opens the log's
folder with steward.log selected, ready to attach to the report.
"""


def test_E11_18_the_log_is_kept_and_report_a_bug_shows_it(session, home, app_factory):
    app = app_factory(extra_env={"STEWARD_LOG": "debug"})
    log = home / ".local" / "state" / "steward" / "steward.log"
    app.wait_for(lambda: log.exists() and "started (pid" in log.read_text(), "the log's first line")

    app.action("app.report-bug")
    app.wait_for(lambda: app.state()["dialog"] == "report-bug", "the Report a Bug dialog")
    # At the debug level every command is written down by name.
    app.wait_for(lambda: "action report-bug" in log.read_text(), "the command in the log")

    app.mouse_click("Show Log", role="button")
    app.wait_for(lambda: app.state()["dialog"] != "report-bug", "the dialog to close")
    app.wait_for(lambda: app.folder()["path"] == str(log.parent)
                 and app.folder()["selection"] == ["steward.log"], "the log, selected in its folder")
