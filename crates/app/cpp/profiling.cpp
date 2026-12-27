// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
#include "steward/profiling.h"

#include <QtCore/QString>
#include <QtCore/QtGlobal>
#include <QtQml/QQmlDebuggingEnabler>

// Allows the QML debug services; must run before the QGuiApplication is made.
void qml_debugging_allow()
{
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    QQmlDebuggingEnabler::enableDebugging(false);
#else
    static QQmlDebuggingEnabler enabler(false);
    Q_UNUSED(enabler);
#endif
}

// Listens on 127.0.0.1:port and waits there until the profiler connects, so
// the whole start-up is recorded. Runs after the QGuiApplication is made and
// before the QML engine.
bool qml_debugging_listen(std::uint16_t port)
{
    return QQmlDebuggingEnabler::startTcpDebugServer(port, QQmlDebuggingEnabler::WaitForClient,
                                                     QStringLiteral("127.0.0.1"));
}
