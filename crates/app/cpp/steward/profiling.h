// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Lets Qt's QML profiler attach, for development only (P14-T69).
#pragma once

#include <cstdint>

void qml_debugging_allow();
bool qml_debugging_listen(std::uint16_t port);
