// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `pivot-app`: Pivot's window and its D-Bus service.
//!
//! - `pivot-app [FILE…]`: opens the window; with files, the wheel for them.
//!   If Pivot already runs, the files go to it and this one ends.
//! - `pivot-app --service`: started by D-Bus activation; the window stays
//!   hidden until a request needs it.
//!
//! Either way the app ends once its window is closed and nothing needs it:
//! no job waiting or running, no job object still on the bus, nobody
//! waiting for an answer.

use std::process::ExitCode;
use std::time::Duration;

// The QML module `Pivot.Ui` is registered by code in the pivot-ui crate;
// the crate must be linked even where no Rust code here names it yet
// (found with cxx-qt 0.10: without it the link fails on
// `cxx_qt_init_crate_pivot_ui`). Any app that embeds Pivot needs the same.
extern crate pivot_ui;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use pivot_ui::{host, service};

const MAIN_QML: &str = "qrc:/qt/qml/Pivot/App/qml/Main.qml";
/// How often the app checks whether it is still needed. Two idle checks in
/// a row end it.
const IDLE_CHECK: Duration = Duration::from_secs(15);

struct Args {
    service: bool,
    uris: Vec<String>,
}

fn args() -> Result<Args, String> {
    let mut out = Args {
        service: false,
        uris: Vec::new(),
    };
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--service" | "--gapplication-service" => out.service = true,
            "--version" => {
                println!("pivot-app {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "-h" | "--help" => {
                println!("usage: pivot-app [--service] [FILE…]");
                std::process::exit(0);
            }
            a if a.starts_with('-') => return Err(format!("unknown option {a}")),
            a => out.uris.push(to_uri(a)),
        }
    }
    Ok(out)
}

/// A command-line file as a `file://` URI.
fn to_uri(arg: &str) -> String {
    if arg.contains("://") {
        return arg.to_string();
    }
    let path = std::path::Path::new(arg);
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    pivot_core::uri::from_path(&path)
}

fn idle() -> bool {
    !host::window_visible()
        && !host::waiting()
        && !service::busy()
        && host::queue().jobs().iter().all(|j| j.state.is_finished())
}

fn main() -> ExitCode {
    let args = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("pivot-app: {e}");
            return ExitCode::from(2);
        }
    };
    // One Pivot per session: hand the files to the one that runs.
    if !args.service && service::forward(&args.uris) {
        return ExitCode::SUCCESS;
    }
    host::set_start_hidden(args.service);

    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("pivot"));
        app.as_mut()
            .set_application_display_name(&QString::from("Pivot"));
        app.as_mut()
            .set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
    }
    // Matches the desktop file, so the shell finds Pivot's icon and name.
    QGuiApplication::set_desktop_file_name(&QString::from(service::BUS_NAME));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(MAIN_QML));
    }
    // For tests: quit as soon as the window has loaded.
    if std::env::var_os("PIVOT_QUIT_AFTER_LOAD").is_some() {
        glib::idle_add_local_once(|| std::process::exit(0));
    }

    let as_service = args.service;
    let _owner = service::serve(move || {
        // Another Pivot took the name first. Started for D-Bus there is
        // nothing left to do; a window opened by hand keeps working alone.
        if as_service {
            eprintln!("pivot-app: {} is taken", service::BUS_NAME);
            std::process::exit(0);
        }
    });

    if !args.uris.is_empty() {
        // Delivered once the event loop runs.
        host::request_wheel(args.uris, None, "", Box::new(|_| {}));
    }

    // Tests shorten the wait (PIVOT_IDLE_CHECK_MS).
    let every = std::env::var("PIVOT_IDLE_CHECK_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(IDLE_CHECK);
    let mut idle_before = false;
    glib::timeout_add_local(every, move || {
        let now = idle();
        if now && idle_before {
            std::process::exit(0);
        }
        idle_before = now;
        glib::ControlFlow::Continue
    });

    let code = app.as_mut().map(|app| app.exec()).unwrap_or(1);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
