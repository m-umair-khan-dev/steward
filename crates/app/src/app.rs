// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starts the Qt application and loads the QML window (ADR 0009).

use std::process::ExitCode;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

/// The gettext domain (po/steward.pot, P6-T04).
const GETTEXT_DOMAIN: &str = "steward";

pub fn run() -> ExitCode {
    init_gettext();
    // A second launch hands its request to the running Steward (P6-T06);
    // `steward add-link URL` and the other commands work the same (P7-T10).
    use steward_core::cli::{self, Parsed};
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `steward mcp`: the door for AI assistants (P13-T06), without Qt.
    if args.first().map(String::as_str) == Some("mcp") {
        return serve_assistants();
    }
    let requests = match cli::parse(&args, &cli::absolute) {
        Parsed::Run(requests) => requests,
        Parsed::Help => {
            println!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        }
        Parsed::Version => {
            println!("steward {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Parsed::Wrong(message) => {
            eprintln!("steward: {message}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    // A second window (P11-T47): asked for by "Move Tab to New Window"
    // (--separate-window), or New Window while Steward already runs.
    let separate = args.iter().any(|a| a == "--separate-window")
        || (args.iter().any(|a| a == "--new-window") && cli::is_running());
    crate::launch::set_secondary(separate);
    if !separate && cli::forward(&requests, "steward") {
        return ExitCode::SUCCESS;
    }
    crate::launch::set_startup(requests);
    // The log (P11-T20) starts before Qt, so a failure while Qt and GTK
    // start up is written down too.
    steward_core::log::init("steward");
    // Qt runs GLib's main loop on Linux. Owning its default context lets the
    // GIO-based engine spawn its futures on it.
    let context = glib::MainContext::default();
    let _guard = context.acquire().expect("own the GLib main context");

    // STEWARD_QML_PROFILE=<port> lets Qt's QML profiler attach on
    // 127.0.0.1:<port>, for measuring what the window costs to make
    // (`make qml-profile`). Only in builds with the `observe` feature.
    #[cfg(feature = "observe")]
    let qml_profile_port = crate::profiling::port();
    #[cfg(feature = "observe")]
    if qml_profile_port.is_some() {
        crate::profiling::ffi::qml_debugging_allow();
    }
    let mut app = QGuiApplication::new();
    #[cfg(feature = "observe")]
    if let Some(port) = qml_profile_port
        && !crate::profiling::ffi::qml_debugging_listen(port)
    {
        steward_core::log_warn!("the QML profiler cannot listen on port {port}");
    }
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("steward"));
        app.as_mut()
            .set_application_display_name(&QString::from("Steward"));
        app.as_mut()
            .set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
        app.as_mut()
            .set_organization_domain(&QString::from("m-umair-khan-dev.github.io"));
        // The Wayland app ID, so the shell matches the window to its desktop file.
        QGuiApplication::set_desktop_file_name(&QString::from(steward_core::APP_ID));
    }
    // The main loop beats once a second; a window that stops responding is
    // written down with what it was busy with.
    steward_core::log::watchdog();
    glib::timeout_add_local(std::time::Duration::from_secs(1), || {
        steward_core::log::beat();
        glib::ControlFlow::Continue
    });
    #[cfg(feature = "pivot")]
    crate::pivot::init();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        let _busy = steward_core::log::busy("start-up: loading the window");
        engine.load(&QUrl::from("qrc:/qt/qml/dev/steward/files/qml/Main.qml"));
    }
    let code = app.as_mut().map(|app| app.exec()).unwrap_or(1);
    steward_core::log_info!("steward exits (code {code})");
    // Development traces still queued (STEWARD_OTLP) go before the process.
    #[cfg(feature = "observe")]
    steward_core::trace::flush();
    // Make sure every setting reached dconf before the process ends.
    gio::Settings::sync();
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// Where the message catalogs are: installed builds use the system's (or
/// the folder named at build time, e.g. /app/share/locale in the Flatpak,
/// P9-T02); test and development builds use the catalogs build.rs compiled
/// from po/.
fn locale_dir() -> &'static str {
    if cfg!(any(debug_assertions, feature = "e2e")) {
        concat!(env!("OUT_DIR"), "/locale")
    } else {
        option_env!("STEWARD_LOCALEDIR").unwrap_or("/usr/share/locale")
    }
}

fn init_gettext() {
    // The locale itself is set by QGuiApplication (setlocale(LC_ALL, "")),
    // before any message is looked up.
    let _ = gettextrs::bindtextdomain(GETTEXT_DOMAIN, locale_dir());
    let _ = gettextrs::bind_textdomain_codeset(GETTEXT_DOMAIN, "UTF-8");
    let _ = gettextrs::textdomain(GETTEXT_DOMAIN);
}

/// `steward mcp` (P13-T06, ADR 0019): serves the Model Context Protocol on
/// stdin and stdout while the gate is on in Preferences › Optional Features.
fn serve_assistants() -> ExitCode {
    use gettextrs::gettext;
    use gio::prelude::*;
    use steward_core::gate::{self, Gate};
    let s = crate::settings::get();
    if !s.boolean("agents-enabled") {
        eprintln!(
            "steward mcp: {}",
            gettext(
                "The assistant gate is off. Turn it on in Steward: Preferences › Optional Features."
            )
        );
        return ExitCode::from(3);
    }
    let entries: Vec<String> = s
        .strv("agent-folders")
        .iter()
        .map(|e| e.to_string())
        .collect();
    let mut server = Gate::new(
        gate::parse_folders(&entries),
        Some(steward_core::index::Index::default_path()),
        Some(gate::default_log()),
    );
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    match server.serve(stdin.lock(), stdout.lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("steward mcp: {error}");
            ExitCode::FAILURE
        }
    }
}
