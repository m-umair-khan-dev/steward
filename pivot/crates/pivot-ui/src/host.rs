// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the presenter and the app's D-Bus service share: the one job queue,
//! and requests that need a window (show the wheel, ask whether an app may
//! run jobs without asking). Plain Rust; the presenter plugs into it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use pivot_core::job::formats_of;
use pivot_core::{JobId, Operation, Queue, Runner};

static QUEUE: OnceLock<Arc<Queue>> = OnceLock::new();

/// Sets the queue Pivot's UI uses. A host that places files its own way
/// (Steward, with Undo) builds the queue with its own `Placer` and sets it
/// before the first window opens. Returns false if one was already set.
pub fn set_queue(queue: Arc<Queue>) -> bool {
    QUEUE.set(queue).is_ok()
}

/// The queue, made with Pivot's own placer if no host set one.
pub fn queue() -> Arc<Queue> {
    Arc::clone(QUEUE.get_or_init(|| Queue::with_default_workers(Runner::detect())))
}

/// What fits these files, and what the wheel's centre says about them.
pub struct Fit {
    pub operations: Vec<Operation>,
    pub count: usize,
    pub bytes: u64,
    /// Each file's size, in the order given.
    pub sizes: Vec<u64>,
}

/// The conversions for files given as `file://` URIs or paths. `Err` names
/// a file Pivot cannot read or work with.
pub fn fit(uris: &[String]) -> Result<Fit, String> {
    fit_with(uris, |registry, formats| registry.operations_for(formats))
}

/// The tools for these files, for the tools wheel.
pub fn tools_fit(uris: &[String]) -> Result<Fit, String> {
    fit_with(uris, |registry, formats| registry.tools_for(formats))
}

fn fit_with(
    uris: &[String],
    offered: impl Fn(&pivot_core::registry::Registry, &[pivot_core::Format]) -> Vec<Operation>,
) -> Result<Fit, String> {
    let paths: Vec<PathBuf> = uris.iter().map(|u| to_path(u)).collect();
    let formats = formats_of(&paths).map_err(|p| p.display().to_string())?;
    let operations = offered(&queue().runner().registry, &formats);
    let sizes: Vec<u64> = paths
        .iter()
        .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .collect();
    Ok(Fit {
        operations,
        count: paths.len(),
        bytes: sizes.iter().sum(),
        sizes,
    })
}

pub fn to_path(uri: &str) -> PathBuf {
    pivot_core::uri::to_path(uri).unwrap_or_else(|| PathBuf::from(uri))
}

/// Where the UI shows requests. The presenter registers itself; a request
/// goes to the first window still open.
pub trait UiSink: Send + Sync {
    /// Shows the wheel for these files; the chosen job writes into
    /// `output_folder` (a folder URI, or empty for beside each file).
    /// False if the window is gone.
    fn show_wheel(
        &self,
        token: u64,
        uris: &[String],
        point: Option<(i32, i32)>,
        output_folder: &str,
    ) -> bool;
    /// Brings the window up, so the person sees jobs another program
    /// started. False if the window is gone.
    fn present(&self) -> bool;
    /// Shows the drop wheel window (the GNOME Shell gesture, P4) for a drag
    /// at screen point `point`; the extension places the window there.
    fn show_drop_target(&self, _point: (i32, i32)) -> bool {
        false
    }
    /// The drag ended: the drop wheel goes unless a drop is being handled.
    fn hide_drop_target(&self) -> bool {
        false
    }
    /// Asks whether `app` may run jobs without showing a window first.
    fn ask_allow(&self, token: u64, app: &str) -> bool;
    /// Shows the tools wheel for these files. False if the window is gone.
    fn show_tools(&self, _uris: &[String]) -> bool {
        false
    }
    /// Opens one tool's window for these files with `options` (a JSON
    /// object) set; answer with [`answer_wheel`] when the person starts it
    /// or closes the window. False if the window is gone.
    fn show_tool(
        &self,
        _token: u64,
        _uris: &[String],
        _operation: &str,
        _output_folder: &str,
        _options: &str,
    ) -> bool {
        false
    }
}

type WheelReply = Box<dyn FnOnce(Option<JobId>) + Send>;
type AllowReply = Box<dyn FnOnce(bool) + Send>;

#[derive(Default)]
struct Requests {
    next: u64,
    sinks: Vec<Arc<dyn UiSink>>,
    wheels: BTreeMap<u64, WheelReply>,
    allows: BTreeMap<u64, AllowReply>,
}

fn requests() -> MutexGuard<'static, Requests> {
    static REQUESTS: OnceLock<Mutex<Requests>> = OnceLock::new();
    REQUESTS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn add_sink(sink: Arc<dyn UiSink>) {
    requests().sinks.push(sink);
}

/// Opens the wheel in a window; `reply` gets the job started, or `None`
/// when the person closed the wheel. False when no window can show it.
pub fn request_wheel(
    uris: Vec<String>,
    point: Option<(i32, i32)>,
    output_folder: &str,
    reply: WheelReply,
) -> bool {
    let (token, sinks) = {
        let mut r = requests();
        r.next += 1;
        let token = r.next;
        r.wheels.insert(token, reply);
        (token, r.sinks.clone())
    };
    for sink in sinks {
        if sink.show_wheel(token, &uris, point, output_folder) {
            return true;
        }
    }
    requests().wheels.remove(&token);
    false
}

/// The window's answer to a wheel request.
pub fn answer_wheel(token: u64, job: Option<JobId>) {
    let reply = requests().wheels.remove(&token);
    if let Some(reply) = reply {
        reply(job);
    }
}

/// Opens one tool's window (a `Run` with `interactive`); `reply` gets the
/// job the person started, or `None` when they closed the window. False
/// when no window can show it.
pub fn request_tool(
    uris: Vec<String>,
    operation: &str,
    output_folder: &str,
    options: &str,
    reply: WheelReply,
) -> bool {
    let (token, sinks) = {
        let mut r = requests();
        r.next += 1;
        let token = r.next;
        r.wheels.insert(token, reply);
        (token, r.sinks.clone())
    };
    for sink in sinks {
        if sink.show_tool(token, &uris, operation, output_folder, options) {
            return true;
        }
    }
    requests().wheels.remove(&token);
    false
}

/// Opens the tools wheel in a window (Steward's Tools…). False when no
/// window can show it.
pub fn request_tools(uris: Vec<String>) -> bool {
    let sinks = requests().sinks.clone();
    sinks.iter().any(|s| s.show_tools(&uris))
}

/// Brings a window up. False when there is none.
pub fn present() -> bool {
    let sinks = requests().sinks.clone();
    sinks.iter().any(|s| s.present())
}

/// The GNOME Shell extension saw a Shift tap during a drag (P4).
pub fn show_drop_target(point: (i32, i32)) -> bool {
    let sinks = requests().sinks.clone();
    sinks.iter().any(|s| s.show_drop_target(point))
}

pub fn hide_drop_target() -> bool {
    let sinks = requests().sinks.clone();
    sinks.iter().any(|s| s.hide_drop_target())
}

/// Whether a request still waits for the person (wheel or allow sheet).
pub fn waiting() -> bool {
    let r = requests();
    !r.wheels.is_empty() || !r.allows.is_empty()
}

static WINDOW_VISIBLE: AtomicBool = AtomicBool::new(false);
static START_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Started by D-Bus activation: the window stays hidden until a request
/// needs it.
pub fn set_start_hidden(hidden: bool) {
    START_HIDDEN.store(hidden, Ordering::SeqCst);
}

pub fn start_hidden() -> bool {
    START_HIDDEN.load(Ordering::SeqCst)
}

/// The window says whether it is on screen; the app quits only when it is
/// not and nothing else needs it.
pub fn set_window_visible(visible: bool) {
    WINDOW_VISIBLE.store(visible, Ordering::SeqCst);
}

pub fn window_visible() -> bool {
    WINDOW_VISIBLE.load(Ordering::SeqCst)
}

/// The host app's look (appearance.schema.json), when Pivot is embedded.
/// `None` in the standalone app, which reads the desktop instead.
static HOST_APPEARANCE: Mutex<Option<String>> = Mutex::new(None);
static APPEARANCE_HOOK: OnceLock<fn(&str)> = OnceLock::new();

/// Called with every new host appearance (Steward writes it to a file for
/// other programs). Set once, before the window loads.
pub fn on_appearance(hook: fn(&str)) -> bool {
    APPEARANCE_HOOK.set(hook).is_ok()
}

pub fn set_host_appearance(json: &str) {
    let changed = {
        let mut slot = HOST_APPEARANCE.lock().unwrap_or_else(|e| e.into_inner());
        if slot.as_deref() == Some(json) {
            false
        } else {
            *slot = Some(json.to_string());
            true
        }
    };
    if changed {
        if let Some(hook) = APPEARANCE_HOOK.get() {
            hook(json);
        }
        crate::service::appearance_changed();
    }
}

pub fn host_appearance() -> Option<String> {
    HOST_APPEARANCE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Asks in a window whether `app` may run jobs without asking each time.
/// False when no window can ask.
pub fn request_allow(app: &str, reply: AllowReply) -> bool {
    let (token, sinks) = {
        let mut r = requests();
        r.next += 1;
        let token = r.next;
        r.allows.insert(token, reply);
        (token, r.sinks.clone())
    };
    for sink in sinks {
        if sink.ask_allow(token, app) {
            return true;
        }
    }
    requests().allows.remove(&token);
    false
}

pub fn answer_allow(token: u64, allowed: bool) {
    let reply = requests().allows.remove(&token);
    if let Some(reply) = reply {
        reply(allowed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;

    struct Gone;
    impl UiSink for Gone {
        fn show_wheel(&self, _: u64, _: &[String], _: Option<(i32, i32)>, _: &str) -> bool {
            false
        }
        fn present(&self) -> bool {
            false
        }
        fn ask_allow(&self, _: u64, _: &str) -> bool {
            false
        }
    }

    struct Here(mpsc::Sender<u64>, AtomicBool);
    impl UiSink for Here {
        fn show_wheel(&self, token: u64, _: &[String], _: Option<(i32, i32)>, _: &str) -> bool {
            self.1.store(true, Ordering::SeqCst);
            self.0.send(token).is_ok()
        }
        fn present(&self) -> bool {
            true
        }
        fn ask_allow(&self, token: u64, _: &str) -> bool {
            self.0.send(token).is_ok()
        }
    }

    #[test]
    fn a_request_reaches_the_first_open_window_and_its_answer_comes_back() {
        add_sink(Arc::new(Gone));
        let (tx, rx) = mpsc::channel();
        add_sink(Arc::new(Here(tx, AtomicBool::new(false))));
        let (got_tx, got) = mpsc::channel();
        assert!(request_wheel(
            vec!["file:///a".into()],
            None,
            "",
            Box::new(move |job| got_tx.send(job).unwrap()),
        ));
        let token = rx.recv().unwrap();
        answer_wheel(token, Some(7));
        assert_eq!(got.recv().unwrap(), Some(7));
        assert!(!waiting());
        assert!(present());
        // A second answer to the same request does nothing.
        answer_wheel(token, Some(8));
        assert!(got.try_recv().is_err());

        let (allow_tx, allowed) = mpsc::channel();
        assert!(request_allow(
            "some-app",
            Box::new(move |ok| allow_tx.send(ok).unwrap())
        ));
        answer_allow(rx.recv().unwrap(), true);
        assert!(allowed.recv().unwrap());
    }
}
