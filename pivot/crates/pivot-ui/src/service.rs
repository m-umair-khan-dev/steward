// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Pivot1 D-Bus service (interfaces/io.github.m_umair_khan_dev.Pivot1.xml),
//! for the standalone app (with `org.freedesktop.Application`) and for an
//! app that embeds Pivot (Steward serves it at its own path, `Host` "steward").
//!
//! Everything here runs on the GUI thread: Qt's event loop on Linux is
//! GLib's, so gio's callbacks arrive there. Queue events come from job
//! threads; signals are sent from there (a connection is thread-safe) and
//! anything that touches the object table hops back with
//! `MainContext::invoke`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use gio::prelude::*;
use glib::variant::{Handle, ObjectPath};
use glib::{Variant, VariantDict, VariantTy};

use crate::{access, appearance, host, reads};
use pivot_core::job::formats_of;
use pivot_core::queue::Event;
use pivot_core::tool::{OptionValue, Options};
use pivot_core::{JobId, JobInfo, OperationId, Request, matrix};

pub const BUS_NAME: &str = "io.github.m_umair_khan_dev.pivot";
pub const PATH: &str = "/io/github/m_umair_khan_dev/pivot";

/// Who serves Pivot1, and where.
pub struct Config {
    /// The object path of the Pivot1 object.
    pub path: String,
    /// The `Host` property: "standalone" or "steward".
    pub host: &'static str,
    /// The `GetAppearance` answer, as JSON (appearance.schema.json).
    pub appearance: fn() -> String,
    /// Whether to serve `org.freedesktop.Application` too (standalone only).
    pub application: bool,
}

impl Config {
    pub fn standalone() -> Self {
        Config {
            path: PATH.to_string(),
            host: "standalone",
            appearance: || appearance::current().to_string(),
            application: true,
        }
    }
}

static CONFIG: OnceLock<Config> = OnceLock::new();

fn config() -> &'static Config {
    CONFIG.get_or_init(Config::standalone)
}

fn root() -> &'static str {
    &config().path
}
const PIVOT1: &str = "io.github.m_umair_khan_dev.Pivot1";
const JOB: &str = "io.github.m_umair_khan_dev.Pivot1.Job";
const APPLICATION: &str = "org.freedesktop.Application";
const ERROR: &str = "io.github.m_umair_khan_dev.Pivot1.Error";
/// Minor version of Pivot1 this build serves.
const VERSION: u32 = 2;
/// How long a finished job's object stays on the bus.
const JOB_LINGER_SECONDS: u32 = 60;

const XML: &str = include_str!("../../../interfaces/io.github.m_umair_khan_dev.Pivot1.xml");
const APPLICATION_XML: &str = r#"<node>
  <interface name="org.freedesktop.Application">
    <method name="Activate">
      <arg type="a{sv}" name="platform_data" direction="in"/>
    </method>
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
</node>"#;

/// The GNOME Shell extension's private door (P4): not part of Pivot1, and
/// served by the standalone app only.
const SHELL1: &str = "io.github.m_umair_khan_dev.pivot.Shell1";
const SHELL1_XML: &str = r#"<node>
  <interface name="io.github.m_umair_khan_dev.pivot.Shell1">
    <method name="ShowDropTarget">
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
    </method>
    <method name="HideDropTarget"/>
  </interface>
</node>"#;

static CONNECTION: OnceLock<gio::DBusConnection> = OnceLock::new();

/// A method call waiting for the person (the wheel, or the allow sheet).
/// Invocations are not `Send`, so they wait here, on the GUI thread, under
/// a key the reply carries back.
enum Waiting {
    Wheel(gio::DBusMethodInvocation),
    Allow {
        invocation: gio::DBusMethodInvocation,
        app: String,
        request: Request,
        staging: Staging,
    },
}

/// Files a `RunFds` call brought: copies of its inputs, and the folder it
/// wants results in, kept open until the job ends.
#[derive(Default)]
struct Staging {
    dir: Option<PathBuf>,
    output: Option<OwnedFd>,
}

impl Staging {
    /// A plain `Run`: no copies, no folder descriptor.
    fn is_empty(&self) -> bool {
        self.dir.is_none() && self.output.is_none()
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        if let Some(dir) = &self.dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[derive(Default)]
struct State {
    node: Option<gio::DBusNodeInfo>,
    jobs: BTreeMap<JobId, gio::RegistrationId>,
    staging: BTreeMap<JobId, Staging>,
    waiting: BTreeMap<u64, Waiting>,
    settings: Vec<gio::Settings>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

fn next_key() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Whether a job object or a waiting call still needs the app.
pub fn busy() -> bool {
    with(|s| !s.jobs.is_empty() || !s.waiting.is_empty())
}

/// Starts serving on the session bus. `lost` runs if another Pivot holds
/// the name (or there is no bus).
pub fn serve(lost: impl Fn() + 'static) -> gio::OwnerId {
    let _ = CONFIG.set(Config::standalone());
    gio::bus_own_name(
        gio::BusType::Session,
        BUS_NAME,
        gio::BusNameOwnerFlags::NONE,
        |connection, _| register(&connection),
        |_, _| {
            // Tests wait for this line instead of polling the bus.
            if std::env::var_os("PIVOT_SAY_READY").is_some() {
                println!("pivot-app: ready");
            }
        },
        move |_, _| lost(),
    )
}

/// Another Pivot already runs: hand it the files (or just raise it).
/// False when no other Pivot answers.
pub fn forward(uris: &[String]) -> bool {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) else {
        return false;
    };
    let owner = bus.call_sync(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "NameHasOwner",
        Some(&(BUS_NAME,).to_variant()),
        Some(VariantTy::new("(b)").expect("valid type")),
        gio::DBusCallFlags::NONE,
        2000,
        None::<&gio::Cancellable>,
    );
    if !owner.is_ok_and(|v| v.child_get::<bool>(0)) {
        return false;
    }
    let empty = VariantDict::new(None).end();
    let (method, args) = if uris.is_empty() {
        ("Activate", Variant::tuple_from_iter([empty]))
    } else {
        (
            "Open",
            Variant::tuple_from_iter([uris.to_variant(), "".to_variant(), empty]),
        )
    };
    bus.call_sync(
        Some(BUS_NAME),
        PATH,
        APPLICATION,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        5000,
        None::<&gio::Cancellable>,
    )
    .is_ok()
}

fn node() -> gio::DBusNodeInfo {
    with(|s| {
        s.node
            .get_or_insert_with(|| {
                gio::DBusNodeInfo::for_xml(XML).expect("the Pivot1 interface file is valid")
            })
            .clone()
    })
}

/// Serves Pivot1 on a connection the host already has (Steward, on its own
/// bus name). Call once, on the GUI thread.
pub fn register_on(connection: &gio::DBusConnection, config: Config) {
    let _ = CONFIG.set(config);
    register(connection);
}

fn register(connection: &gio::DBusConnection) {
    let _ = CONNECTION.set(connection.clone());
    let node = node();
    let pivot = node
        .lookup_interface(PIVOT1)
        .expect("Pivot1 in the interface file");
    let result = connection
        .register_object(root(), &pivot)
        .method_call(|connection, sender, _, _, method, params, invocation| {
            pivot1_call(&connection, sender, method, &params, invocation)
        })
        .property(|_, _, _, _, name| match name {
            "Version" => VERSION.to_variant(),
            "Host" => config().host.to_variant(),
            _ => "".to_variant(),
        })
        .build();
    if let Err(e) = result {
        eprintln!("pivot: cannot serve {PIVOT1}: {e}");
    }

    if config().application {
        register_application(connection);
        register_shell(connection);
    }
    host::queue().subscribe(job_event);
    watch_appearance(connection);
}

fn register_shell(connection: &gio::DBusConnection) {
    let node = gio::DBusNodeInfo::for_xml(SHELL1_XML).expect("valid XML");
    let interface = node.lookup_interface(SHELL1).expect("interface");
    let result = connection
        .register_object(PATH, &interface)
        .method_call(|_, _, _, _, method, params, invocation| match method {
            "ShowDropTarget" => {
                let x: i32 = params.child_get(0);
                let y: i32 = params.child_get(1);
                host::show_drop_target((x, y));
                invocation.return_value(None);
            }
            "HideDropTarget" => {
                host::hide_drop_target();
                invocation.return_value(None);
            }
            _ => invocation.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", method),
        })
        .build();
    if let Err(e) = result {
        eprintln!("pivot: cannot serve {SHELL1}: {e}");
    }
}

fn register_application(connection: &gio::DBusConnection) {
    let app_node = gio::DBusNodeInfo::for_xml(APPLICATION_XML).expect("valid XML");
    let application = app_node.lookup_interface(APPLICATION).expect("interface");
    let result = connection
        .register_object(PATH, &application)
        .method_call(|_, _, _, _, method, params, invocation| match method {
            "Activate" => {
                host::present();
                invocation.return_value(None);
            }
            "Open" => {
                let uris: Vec<String> = params.child_get(0);
                if uris.is_empty() || !host::request_wheel(uris, None, "", Box::new(|_| {})) {
                    host::present();
                }
                invocation.return_value(None);
            }
            _ => invocation.return_dbus_error(
                "org.freedesktop.DBus.Error.NotSupported",
                "Pivot has no application actions",
            ),
        })
        .build();
    if let Err(e) = result {
        eprintln!("pivot: cannot serve {APPLICATION}: {e}");
    }
}

/// Sends `AppearanceChanged` when the desktop's look changes.
fn watch_appearance(connection: &gio::DBusConnection) {
    let source = gio::SettingsSchemaSource::default();
    let mut watched = Vec::new();
    for schema in [
        "org.gnome.desktop.interface",
        "org.gnome.desktop.a11y.interface",
    ] {
        if source
            .as_ref()
            .and_then(|s| s.lookup(schema, true))
            .is_none()
        {
            continue;
        }
        let settings = gio::Settings::new(schema);
        let connection = connection.clone();
        settings.connect_changed(None, move |_, key| {
            let wanted = [
                "color-scheme",
                "text-scaling-factor",
                "enable-animations",
                "font-name",
                "high-contrast",
            ];
            if wanted.contains(&key) {
                let json = (config().appearance)();
                let _ = connection.emit_signal(
                    None::<&str>,
                    root(),
                    PIVOT1,
                    "AppearanceChanged",
                    Some(&(json,).to_variant()),
                );
            }
        });
        watched.push(settings);
    }
    with(|s| s.settings = watched);
}

fn error(invocation: gio::DBusMethodInvocation, name: &str, message: &str) {
    invocation.return_dbus_error(&format!("{ERROR}.{name}"), message);
}

fn pivot1_call(
    connection: &gio::DBusConnection,
    sender: Option<&str>,
    method: &str,
    params: &Variant,
    invocation: gio::DBusMethodInvocation,
) {
    match method {
        "GetCapabilities" => {
            let filter: String = params.child_get(0);
            let caps = host::queue()
                .runner()
                .registry
                .capabilities((!filter.is_empty()).then_some(filter.as_str()));
            let json = serde_json::to_string(&caps).unwrap_or_default();
            invocation.return_value(Some(&(json,).to_variant()));
        }
        "OperationsFor" => {
            let uris: Vec<String> = params.child_get(0);
            match paths(&uris).and_then(|p| formats_of(&p).map_err(|f| Refusal::not_supported(&f)))
            {
                Ok(formats) => {
                    let queue = host::queue();
                    let registry = &queue.runner().registry;
                    let ops = [
                        registry.operations_for(&formats),
                        registry.tools_for(&formats),
                    ]
                    .concat();
                    let json = serde_json::to_string(&ops).unwrap_or_default();
                    invocation.return_value(Some(&(json,).to_variant()));
                }
                Err(r) => error(invocation, r.name, &r.message),
            }
        }
        "Wheel" | "Tools" | "Read" if !may_read(connection, sender) => error(
            invocation,
            "NotAllowed",
            "this program has not been allowed to use Pivot",
        ),
        "Wheel" | "Tools" => {
            let uris: Vec<String> = params.child_get(0);
            let rtl: bool = params.child_get(1);
            let model = if method == "Wheel" {
                reads::wheel(&uris, rtl)
            } else {
                reads::tools(&uris, rtl)
            };
            invocation.return_value(Some(&(model.to_string(),).to_variant()));
        }
        "Read" => {
            let kind: String = params.child_get(0);
            let uri: String = params.child_get(1);
            let args: String = params.child_get(2);
            let args = serde_json::from_str(&args).unwrap_or(serde_json::Value::Null);
            // The engines take their time: they read on a thread, and the
            // answer goes back from the main loop (an invocation stays there).
            glib::MainContext::default().spawn_local(async move {
                let read = gio::spawn_blocking(move || reads::read(&kind, &uri, &args)).await;
                match read {
                    Ok(Some(result)) => {
                        invocation.return_value(Some(&(result.to_string(),).to_variant()))
                    }
                    Ok(None) => error(invocation, "InvalidArgs", "no reader by that name"),
                    Err(_) => error(invocation, "Failed", "the reader stopped"),
                }
            });
        }
        "GetAppearance" => {
            let json = (config().appearance)();
            invocation.return_value(Some(&(json,).to_variant()));
        }
        "Run" => {
            let operation: String = params.child_get(0);
            let uris: Vec<String> = params.child_get(1);
            let hints = Hints::of(&params.child_value(2));
            let request = paths(&uris).and_then(|inputs| {
                let folder = hints.folder()?;
                let options = hints
                    .options
                    .clone()
                    .map_err(|e| Refusal::new("InvalidArgs", e))?;
                prepare(&operation, inputs, folder, hints.replace_original, options)
            });
            match request {
                Ok(request) => start(
                    connection,
                    sender,
                    &hints,
                    request,
                    Staging::default(),
                    invocation,
                ),
                Err(r) => error(invocation, r.name, &r.message),
            }
        }
        "RunFds" => run_fds(connection, sender, params, invocation),
        "ShowWheel" => {
            let uris: Vec<String> = params.child_get(0);
            let hints = Hints::of(&params.child_value(1));
            if uris.is_empty() {
                return error(invocation, "InvalidArgs", "no files given");
            }
            let key = next_key();
            with(|s| s.waiting.insert(key, Waiting::Wheel(invocation)));
            let folder = hints.output_folder.clone().unwrap_or_default();
            let shown = host::request_wheel(
                uris,
                hints.point,
                &folder,
                Box::new(move |job| {
                    glib::MainContext::default().invoke(move || wheel_answered(key, job))
                }),
            );
            if !shown && let Some(Waiting::Wheel(invocation)) = with(|s| s.waiting.remove(&key)) {
                invocation.return_dbus_error(
                    "org.freedesktop.DBus.Error.Failed",
                    "Pivot has no window to show the wheel in",
                );
            }
        }
        _ => invocation.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", method),
    }
}

/// Why a call was refused: the error's last part and a message.
#[derive(Debug, PartialEq)]
struct Refusal {
    name: &'static str,
    message: String,
}

impl Refusal {
    fn new(name: &'static str, message: impl Into<String>) -> Self {
        Refusal {
            name,
            message: message.into(),
        }
    }

    fn not_supported(file: &Path) -> Self {
        Refusal::new(
            "NotSupported",
            format!("Pivot cannot work with {}", file.display()),
        )
    }
}

/// The optional keys of a call's `hints`. Unknown keys are ignored.
#[derive(Debug)]
struct Hints {
    output_folder: Option<String>,
    interactive: bool,
    replace_original: bool,
    point: Option<(i32, i32)>,
    output_fd: Option<i32>,
    /// A tool's options: `options` as a JSON object in a string, as the
    /// interface documents, or as a{sv}. Bad JSON is kept as the reason.
    options: Result<Options, String>,
}

impl Hints {
    fn of(v: &Variant) -> Self {
        let d = VariantDict::new(Some(v));
        let get_bool =
            |key: &str, default: bool| d.lookup::<bool>(key).ok().flatten().unwrap_or(default);
        Hints {
            output_folder: d
                .lookup::<String>("output_folder")
                .ok()
                .flatten()
                .filter(|s| !s.is_empty()),
            interactive: get_bool("interactive", true),
            replace_original: get_bool("replace_original", false),
            point: d.lookup::<(i32, i32)>("point").ok().flatten(),
            output_fd: d
                .lookup_value("output_fd", Some(VariantTy::HANDLE))
                .and_then(|v| v.get::<Handle>())
                .map(|h| h.0),
            options: if let Some(v) = d.lookup_value("options", Some(VariantTy::VARDICT)) {
                Ok(options_of(&v))
            } else if let Ok(Some(json)) = d.lookup::<String>("options") {
                options_from_json(&json)
            } else {
                Ok(Options::new())
            },
        }
    }

    /// The output folder, which must be a folder that exists.
    fn folder(&self) -> Result<Option<PathBuf>, Refusal> {
        let Some(text) = &self.output_folder else {
            return Ok(None);
        };
        let path = pivot_core::uri::to_path(text)
            .ok_or_else(|| Refusal::new("InvalidArgs", format!("not a local folder: {text}")))?;
        if !path.is_dir() {
            return Err(Refusal::new(
                "InvalidArgs",
                format!("no such folder: {}", path.display()),
            ));
        }
        Ok(Some(path))
    }
}

fn paths(uris: &[String]) -> Result<Vec<PathBuf>, Refusal> {
    if uris.is_empty() {
        return Err(Refusal::new("InvalidArgs", "no files given"));
    }
    uris.iter()
        .map(|u| {
            pivot_core::uri::to_path(u)
                .ok_or_else(|| Refusal::new("InvalidArgs", format!("not a local file: {u}")))
        })
        .collect()
}

/// A tool's options from an a{sv}: booleans, numbers of any width and
/// strings. Values of other types are left out, as unknown keys are.
fn options_of(v: &Variant) -> Options {
    v.iter()
        .filter_map(|entry| {
            let key: String = entry.child_get(0);
            let value = entry.child_value(1).as_variant()?;
            let value = if let Some(b) = value.get::<bool>() {
                OptionValue::Bool(b)
            } else if let Some(t) = value.str() {
                OptionValue::Text(t.to_string())
            } else if let Some(n) = value.get::<f64>() {
                OptionValue::Number(n)
            } else if let Some(n) = value.get::<i32>() {
                OptionValue::Number(n.into())
            } else if let Some(n) = value.get::<u32>() {
                OptionValue::Number(n.into())
            } else if let Some(n) = value.get::<i64>() {
                OptionValue::Number(n as f64)
            } else {
                OptionValue::Number(value.get::<u64>()? as f64)
            };
            Some((key, value))
        })
        .collect()
}

/// A tool's options from the JSON string form of the `options` hint.
fn options_from_json(json: &str) -> Result<Options, String> {
    if json.trim().is_empty() {
        return Ok(Options::new());
    }
    serde_json::from_str(json)
        .map_err(|e| format!("options is not a JSON object of plain values: {e}"))
}

/// Checks an operation and a tool's options against the inputs and makes
/// the request.
fn prepare(
    operation: &str,
    inputs: Vec<PathBuf>,
    output_folder: Option<PathBuf>,
    replace_original: bool,
    options: Options,
) -> Result<Request, Refusal> {
    let unknown = || Refusal::new("UnknownOperation", format!("no operation {operation}"));
    // Over D-Bus only stable ids count, never the short forms the command
    // line takes ("mp3").
    if !operation.contains(':') {
        return Err(unknown());
    }
    let id = OperationId::parse(operation).ok_or_else(unknown)?;
    let formats = formats_of(&inputs).map_err(|f| Refusal::not_supported(&f))?;
    let queue = host::queue();
    let registry = &queue.runner().registry;
    if let Some(tool) = id.tool_of() {
        if !registry.offers(&formats, &id) {
            let missing = formats.iter().all(|f| !tool.engines(*f).is_empty());
            return Err(if missing {
                Refusal::new(
                    "EngineMissing",
                    format!("no installed program does {} for these files", tool.label()),
                )
            } else {
                Refusal::new(
                    "NotSupported",
                    format!("{} does not work on these files", tool.label()),
                )
            });
        }
        pivot_core::tool::resolve(&tool.options(&formats), &options)
            .and_then(|resolved| tool.check(&resolved))
            .map_err(|e| Refusal::new("InvalidArgs", e))?;
    } else if !registry.offers(&formats, &id) {
        let target = id.target().ok_or_else(unknown)?;
        // Pivot knows the conversion but no engine for it is installed.
        if formats
            .iter()
            .all(|f| matrix::targets(*f).contains(&target))
        {
            return Err(Refusal::new(
                "EngineMissing",
                format!("no installed program makes {}", target.label()),
            ));
        }
        return Err(Refusal::new(
            "NotSupported",
            format!("these files cannot become {}", target.label()),
        ));
    }
    Ok(Request {
        operation: id,
        inputs,
        output_folder,
        replace_original,
        options,
    })
}

/// The program behind a caller's bus name.
fn caller(connection: &gio::DBusConnection, sender: Option<&str>) -> String {
    caller_pid(connection, sender)
        .map(access::app_of_pid)
        .unwrap_or_default()
}

/// Whether a caller may have Pivot read files it names (`Wheel`, `Tools`,
/// `Read`): a program outside a sandbox could read them itself; a Flatpak
/// or snap only once the person has allowed it (as for `Run` without the
/// window). One that cannot be told may not.
fn may_read(connection: &gio::DBusConnection, sender: Option<&str>) -> bool {
    caller_pid(connection, sender).is_some_and(|pid| {
        !access::sandboxed_pid(pid) || access::is_allowed(&access::app_of_pid(pid))
    })
}

fn caller_pid(connection: &gio::DBusConnection, sender: Option<&str>) -> Option<u32> {
    let sender = sender?;
    connection
        .call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "GetConnectionUnixProcessID",
            Some(&(sender,).to_variant()),
            Some(VariantTy::new("(u)").expect("valid type")),
            gio::DBusCallFlags::NONE,
            2000,
            None::<&gio::Cancellable>,
        )
        .ok()
        .map(|v| v.child_get::<u32>(0))
}

/// Starts a checked request. With `interactive` (the default) the window
/// comes up so the person sees the job. Without, the calling program must
/// have been allowed once; if it has not, the person is asked now.
fn start(
    connection: &gio::DBusConnection,
    sender: Option<&str>,
    hints: &Hints,
    request: Request,
    staging: Staging,
    invocation: gio::DBusMethodInvocation,
) {
    if hints.interactive {
        // A tool with options opens its window, set as asked; the job is
        // the one the person starts there.
        if staging.is_empty() && has_options(&request) {
            let key = next_key();
            with(|s| s.waiting.insert(key, Waiting::Wheel(invocation)));
            let uris = request
                .inputs
                .iter()
                .map(|p| pivot_core::uri::from_path(p))
                .collect();
            let folder = request
                .output_folder
                .as_deref()
                .map(pivot_core::uri::from_path)
                .unwrap_or_default();
            let options = serde_json::to_string(&request.options).unwrap_or_else(|_| "{}".into());
            let shown = host::request_tool(
                uris,
                &request.operation.0,
                &folder,
                &options,
                Box::new(move |job| {
                    glib::MainContext::default().invoke(move || wheel_answered(key, job))
                }),
            );
            if shown {
                return;
            }
            let Some(Waiting::Wheel(back)) = with(|s| s.waiting.remove(&key)) else {
                return;
            };
            host::present();
            return reply_job(back, launch(request, staging));
        }
        host::present();
        return reply_job(invocation, launch(request, staging));
    }
    let app = caller(connection, sender);
    if access::is_allowed(&app) {
        return reply_job(invocation, launch(request, staging));
    }
    if app.is_empty() {
        return error(
            invocation,
            "NotAllowed",
            "Pivot cannot tell which program is asking",
        );
    }
    let key = next_key();
    with(|s| {
        s.waiting.insert(
            key,
            Waiting::Allow {
                invocation,
                app: app.clone(),
                request,
                staging,
            },
        )
    });
    let asked = host::request_allow(
        &app,
        Box::new(move |allowed| {
            glib::MainContext::default().invoke(move || allow_answered(key, allowed))
        }),
    );
    if !asked {
        allow_answered(key, false);
    }
}

/// Whether the request runs a tool that shows options for its files.
fn has_options(request: &Request) -> bool {
    let Some(tool) = request
        .operation
        .0
        .strip_prefix("tool:")
        .and_then(pivot_core::tool::by_name)
    else {
        return false;
    };
    let formats: Vec<_> = request
        .inputs
        .iter()
        .filter_map(|p| pivot_core::format::sniff(p).ok().flatten())
        .collect();
    !tool.options(&formats).is_empty()
}

fn allow_answered(key: u64, allowed: bool) {
    let Some(Waiting::Allow {
        invocation,
        app,
        request,
        staging,
    }) = with(|s| s.waiting.remove(&key))
    else {
        return;
    };
    if !allowed {
        return error(
            invocation,
            "NotAllowed",
            &format!("{app} may not run jobs without showing Pivot"),
        );
    }
    if let Err(e) = access::allow(&app) {
        eprintln!("pivot: cannot remember that {app} is allowed: {e}");
    }
    reply_job(invocation, launch(request, staging));
}

fn wheel_answered(key: u64, job: Option<JobId>) {
    let Some(Waiting::Wheel(invocation)) = with(|s| s.waiting.remove(&key)) else {
        return;
    };
    match job {
        Some(id) => {
            expose(id);
            reply_path(invocation, &job_path(id));
        }
        None => reply_path(invocation, "/"),
    }
}

fn launch(request: Request, staging: Staging) -> JobId {
    let id = host::queue().start(request);
    with(|s| {
        if staging.dir.is_some() || staging.output.is_some() {
            s.staging.insert(id, staging);
        }
    });
    expose(id);
    // A job that failed at once finished before its object existed.
    if host::queue()
        .job(id)
        .is_some_and(|info| info.state.is_finished())
    {
        finished(id);
    }
    id
}

fn reply_job(invocation: gio::DBusMethodInvocation, id: JobId) {
    reply_path(invocation, &job_path(id));
}

fn reply_path(invocation: gio::DBusMethodInvocation, path: &str) {
    let path = ObjectPath::try_from(path.to_string()).expect("a valid object path");
    invocation.return_value(Some(&(path,).to_variant()));
}

fn job_path(id: JobId) -> String {
    format!("{}/job/{id}", root())
}

/// Tells clients the host's look changed (Steward calls this when its
/// Appearance settings change).
pub fn appearance_changed() {
    if let Some(connection) = CONNECTION.get() {
        let json = (config().appearance)();
        let _ = connection.emit_signal(
            None::<&str>,
            root(),
            PIVOT1,
            "AppearanceChanged",
            Some(&(json,).to_variant()),
        );
    }
}

/// Puts a job's object on the bus.
fn expose(id: JobId) {
    let Some(connection) = CONNECTION.get() else {
        return;
    };
    if with(|s| s.jobs.contains_key(&id)) {
        return;
    }
    let node = node();
    let interface = node
        .lookup_interface(JOB)
        .expect("Job in the interface file");
    let result = connection
        .register_object(&job_path(id), &interface)
        .method_call(move |_, _, _, _, method, _, invocation| match method {
            "Cancel" => {
                host::queue().cancel(id);
                invocation.return_value(None);
            }
            _ => invocation.return_dbus_error("org.freedesktop.DBus.Error.UnknownMethod", method),
        })
        .property(move |_, _, _, _, name| {
            let info = host::queue().job(id);
            match name {
                "State" => info
                    .map(|i| i.state.as_str())
                    .unwrap_or("done")
                    .to_variant(),
                "Progress" => info.map(|i| progress(&i)).unwrap_or(1.0).to_variant(),
                "Operation" => info.map(|i| i.operation).unwrap_or_default().to_variant(),
                "Result" => info
                    .and_then(|i| i.result)
                    .and_then(|r| serde_json::to_string(&r).ok())
                    .unwrap_or_default()
                    .to_variant(),
                _ => "".to_variant(),
            }
        })
        .build();
    match result {
        Ok(registration) => with(|s| {
            s.jobs.insert(id, registration);
        }),
        Err(e) => eprintln!("pivot: cannot put job {id} on the bus: {e}"),
    }
}

fn progress(info: &JobInfo) -> f64 {
    info.progress.unwrap_or(-1.0)
}

/// Runs on a job thread for every queue event.
fn job_event(event: &Event) {
    let Some(connection) = CONNECTION.get() else {
        return;
    };
    let (info, done) = match event {
        Event::Added(_) => return,
        Event::Changed(info) => (info, false),
        Event::Finished(info) => (info, true),
    };
    let path = job_path(info.id);
    let changed = VariantDict::new(None);
    changed.insert_value("State", &info.state.as_str().to_variant());
    changed.insert_value("Progress", &progress(info).to_variant());
    let properties = Variant::tuple_from_iter([
        JOB.to_variant(),
        changed.end(),
        Vec::<String>::new().to_variant(),
    ]);
    let _ = connection.emit_signal(
        None::<&str>,
        &path,
        "org.freedesktop.DBus.Properties",
        "PropertiesChanged",
        Some(&properties),
    );
    if done {
        let result = info
            .result
            .as_ref()
            .and_then(|r| serde_json::to_string(r).ok())
            .unwrap_or_default();
        let _ = connection.emit_signal(
            None::<&str>,
            &path,
            JOB,
            "Finished",
            Some(&(result,).to_variant()),
        );
        let id = info.id;
        glib::MainContext::default().invoke(move || finished(id));
    } else {
        let _ = connection.emit_signal(
            None::<&str>,
            &path,
            JOB,
            "Progress",
            Some(&(progress(info), info.detail.clone()).to_variant()),
        );
    }
}

/// A job ended: its copies go now, its object a minute later.
fn finished(id: JobId) {
    drop(with(|s| s.staging.remove(&id)));
    if !with(|s| s.jobs.contains_key(&id)) {
        return;
    }
    glib::timeout_add_seconds_local_once(JOB_LINGER_SECONDS, move || {
        if let Some(registration) = with(|s| s.jobs.remove(&id))
            && let Some(connection) = CONNECTION.get()
        {
            let _ = connection.unregister_object(registration);
        }
    });
}

/// `RunFds`: the inputs come as open files. They are copied into a private
/// folder first (Pivot's engines run sandboxed and read paths), and results
/// go to `output_fd` or `output_folder`.
fn run_fds(
    connection: &gio::DBusConnection,
    sender: Option<&str>,
    params: &Variant,
    invocation: gio::DBusMethodInvocation,
) {
    let operation: String = params.child_get(0);
    let handles = params.child_value(1);
    let names: Vec<String> = params.child_get(2);
    let hints = Hints::of(&params.child_value(3));
    let list = invocation.message().unix_fd_list();
    let take = |index: i32| -> Result<OwnedFd, Refusal> {
        list.as_ref()
            .and_then(|l| l.get(index).ok())
            .ok_or_else(|| Refusal::new("InvalidArgs", format!("no file descriptor {index}")))
    };
    let prepared = (|| {
        let count = handles.n_children();
        if count == 0 || count != names.len() {
            return Err(Refusal::new(
                "InvalidArgs",
                "give one name for each file descriptor",
            ));
        }
        let mut staging = Staging::default();
        let output = match hints.output_fd {
            Some(index) => {
                let fd = take(index)?;
                let folder = folder_of_fd(&fd);
                staging.output = Some(fd);
                Some(folder)
            }
            None => hints.folder()?,
        };
        let Some(output) = output else {
            return Err(Refusal::new(
                "InvalidArgs",
                "RunFds needs output_fd or output_folder",
            ));
        };
        let dir = incoming_dir().map_err(|e| Refusal::new("InvalidArgs", e.to_string()))?;
        staging.dir = Some(dir.clone());
        let mut inputs = Vec::with_capacity(count);
        for (i, name) in names.iter().enumerate() {
            let index = handles
                .child_value(i)
                .get::<Handle>()
                .map(|h| h.0)
                .ok_or_else(|| Refusal::new("InvalidArgs", "fds must be handles"))?;
            let name = safe_name(name)
                .ok_or_else(|| Refusal::new("InvalidArgs", format!("not a file name: {name}")))?;
            // Each input in its own folder, so two inputs may share a name.
            let target = dir.join(i.to_string());
            std::fs::create_dir(&target).map_err(|e| Refusal::new("InvalidArgs", e.to_string()))?;
            let target = target.join(name);
            let mut from = std::fs::File::from(take(index)?);
            let mut to = std::fs::File::create(&target)
                .map_err(|e| Refusal::new("InvalidArgs", e.to_string()))?;
            std::io::copy(&mut from, &mut to)
                .map_err(|e| Refusal::new("InvalidArgs", format!("cannot read {name}: {e}")))?;
            inputs.push(target);
        }
        let options = hints
            .options
            .clone()
            .map_err(|e| Refusal::new("InvalidArgs", e))?;
        let request = prepare(&operation, inputs, Some(output), false, options)?;
        Ok((request, staging))
    })();
    match prepared {
        Ok((request, staging)) => start(connection, sender, &hints, request, staging, invocation),
        Err(r) => error(invocation, r.name, &r.message),
    }
}

/// A folder descriptor as a path Pivot can write into: its real path when
/// that is visible here, else through `/proc/self/fd`.
fn folder_of_fd(fd: &OwnedFd) -> PathBuf {
    let proc = PathBuf::from(format!("/proc/self/fd/{}", fd.as_raw_fd()));
    match std::fs::read_link(&proc) {
        Ok(real) if real.is_absolute() && real.is_dir() => real,
        _ => proc,
    }
}

/// A display name made safe to use as one file name.
fn safe_name(name: &str) -> Option<&str> {
    let name = name.rsplit('/').next()?;
    (!name.is_empty() && name != "." && name != ".." && !name.contains('\0')).then_some(name)
}

fn incoming_dir() -> std::io::Result<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    let dir =
        base.join("pivot")
            .join("incoming")
            .join(format!("{}-{}", std::process::id(), next_key()));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_file_names_are_used() {
        assert_eq!(safe_name("a.mp3"), Some("a.mp3"));
        assert_eq!(safe_name("../../etc/passwd"), Some("passwd"));
        assert_eq!(safe_name("folder/"), None);
        assert_eq!(safe_name(".."), None);
        assert_eq!(safe_name(""), None);
    }

    #[test]
    fn over_dbus_only_stable_operation_ids_count() {
        let r = prepare(
            "mp3",
            vec![PathBuf::from("/nope")],
            None,
            false,
            Options::new(),
        )
        .unwrap_err();
        assert_eq!(r.name, "UnknownOperation");
        let r = prepare(
            "convert:nothing/else",
            vec![PathBuf::from("/nope")],
            None,
            false,
            Options::new(),
        )
        .unwrap_err();
        assert_eq!(r.name, "UnknownOperation");
    }

    #[test]
    fn options_come_from_any_plain_variant() {
        let d = VariantDict::new(None);
        d.insert("level", "strong");
        d.insert("strip_metadata", false);
        d.insert("width", 640i32);
        d.insert("scale", 0.5f64);
        d.insert("ignored", (1i32, 2i32));
        let o = options_of(&d.end());
        assert_eq!(o["level"], OptionValue::Text("strong".into()));
        assert_eq!(o["strip_metadata"], OptionValue::Bool(false));
        assert_eq!(o["width"], OptionValue::Number(640.0));
        assert_eq!(o["scale"], OptionValue::Number(0.5));
        assert!(!o.contains_key("ignored"));
    }

    #[test]
    fn options_come_from_a_json_string_too() {
        let o =
            options_from_json(r#"{"level": "light", "strip_metadata": true, "width": 3}"#).unwrap();
        assert_eq!(o["level"], OptionValue::Text("light".into()));
        assert_eq!(o["strip_metadata"], OptionValue::Bool(true));
        assert_eq!(o["width"], OptionValue::Number(3.0));
        assert!(options_from_json("").unwrap().is_empty());
        assert!(options_from_json("[1]").is_err());
        assert!(options_from_json(r#"{"a": {"b": 1}}"#).is_err());
    }

    #[test]
    fn files_must_be_local() {
        assert_eq!(paths(&[]).unwrap_err().name, "InvalidArgs");
        assert_eq!(
            paths(&["https://example.com/a.png".into()])
                .unwrap_err()
                .name,
            "InvalidArgs"
        );
        assert_eq!(
            paths(&["file:///tmp/a%20b.png".into()]).unwrap(),
            [PathBuf::from("/tmp/a b.png")]
        );
    }

    #[test]
    fn the_interface_file_parses_and_has_both_interfaces() {
        let node = gio::DBusNodeInfo::for_xml(XML).unwrap();
        assert!(node.lookup_interface(PIVOT1).is_some());
        assert!(node.lookup_interface(JOB).is_some());
        assert!(gio::DBusNodeInfo::for_xml(APPLICATION_XML).is_ok());
    }
}
