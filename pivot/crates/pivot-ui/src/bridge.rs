// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The presenter: `PivotHost`, the one QObject in `Pivot.Ui`. It publishes
//! the job list as JSON, answers what fits a set of files, and passes the
//! QML's choices to the job queue. Logic stays in plain Rust (`host`,
//! `wheel`); this file only crosses into Qt (Steward's ADR 0009 pattern).

#![allow(unsafe_code)] // cxx-qt bridges need `unsafe extern "C++"`.

use std::pin::Pin;
use std::sync::Arc;

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;
use pivot_core::queue::Event;
use pivot_core::{JobInfo, OperationId, Request};

use crate::host::{self, UiSink};
use crate::wheel;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[namespace = "Qt"]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qguiapplication.h");
        type KeyboardModifiers = cxx_qt_lib::KeyboardModifiers;
    }

    // Declared again from cxx-qt-lib, which offers it only on an instance.
    #[namespace = "rust::cxxqtlib1"]
    unsafe extern "C++" {
        #[rust_name = "keyboard_modifiers_now"]
        fn qguiapplicationKeyboardModifiers() -> KeyboardModifiers;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// The jobs, oldest first, as JSON (`pivot_core::JobInfo` objects).
        #[qproperty(QString, jobs)]
        /// How many jobs are waiting or running.
        #[qproperty(i32, busy)]
        type PivotHost = super::PivotHostRust;

        /// A job finished; `result` follows interfaces/job.schema.json.
        #[qsignal]
        #[cxx_name = "jobFinished"]
        fn job_finished(self: Pin<&mut PivotHost>, id: i64, result: QString);

        /// Another program asked for the wheel (D-Bus ShowWheel). Answer
        /// with `wheelClosed(token, job)`.
        #[qsignal]
        #[cxx_name = "wheelRequested"]
        fn wheel_requested(
            self: Pin<&mut PivotHost>,
            token: i64,
            uris: QString,
            x: i32,
            y: i32,
            output_folder: QString,
        );

        /// The GNOME Shell extension asks for the drop wheel window at a
        /// screen point (P4), or says the drag ended.
        #[qsignal]
        #[cxx_name = "dropTargetRequested"]
        fn drop_target_requested(self: Pin<&mut PivotHost>, x: i32, y: i32);
        #[qsignal]
        #[cxx_name = "dropTargetDismissed"]
        fn drop_target_dismissed(self: Pin<&mut PivotHost>);

        /// Another program started a job and the person should see it.
        #[qsignal]
        #[cxx_name = "presentRequested"]
        fn present_requested(self: Pin<&mut PivotHost>);

        /// Steward's Tools… asked for the tools wheel for these files (a
        /// JSON list of URIs).
        #[qsignal]
        #[cxx_name = "toolsRequested"]
        fn tools_requested(self: Pin<&mut PivotHost>, uris: QString);

        /// Another program ran a tool with `interactive` (D-Bus Run): open
        /// its window for these files (a JSON list of URIs) with `options`
        /// (a JSON object) set. Answer with `wheelClosed(token, job)` when
        /// the person starts it, or with job -1 when they close it.
        #[qsignal]
        #[cxx_name = "toolRequested"]
        fn tool_requested(
            self: Pin<&mut PivotHost>,
            token: i64,
            uris: QString,
            operation: QString,
            output_folder: QString,
            options: QString,
        );

        /// What `readMetadata(uri)` found: `{"fields": [...]}` (each with key,
        /// group, name, value, editable, removable) or `{"error": "..."}`.
        #[qsignal]
        #[cxx_name = "metadataRead"]
        fn metadata_read(self: Pin<&mut PivotHost>, uri: QString, result: QString);

        /// What `readPreview(uri)` found: `{"source": "file:///..."}`, a
        /// picture to draw on (a video's frame), or `{"error": "..."}`.
        #[qsignal]
        #[cxx_name = "previewRead"]
        fn preview_read(self: Pin<&mut PivotHost>, uri: QString, result: QString);

        /// What `readTimeline(uri)` found: `{"duration": seconds, "strip":
        /// "file:///..." or null, "video": bool}`, or `{"error": "..."}`.
        #[qsignal]
        #[cxx_name = "timelineRead"]
        fn timeline_read(self: Pin<&mut PivotHost>, uri: QString, result: QString);

        /// What `readFrame(uri, seconds)` found: `{"source": "file:///..."}`
        /// or `{"error": "..."}`.
        #[qsignal]
        #[cxx_name = "frameRead"]
        fn frame_read(self: Pin<&mut PivotHost>, uri: QString, seconds: f64, result: QString);

        /// What `readPages(uri)` found: `{"count": pages}` or
        /// `{"error": "..."}`. Each page's picture follows as `pageRead`.
        #[qsignal]
        #[cxx_name = "pagesRead"]
        fn pages_read(self: Pin<&mut PivotHost>, uri: QString, result: QString);

        /// A small picture of one page (from 1) after `readPages(uri)`:
        /// `{"source": "file:///..."}` or `{"error": "..."}`.
        #[qsignal]
        #[cxx_name = "pageRead"]
        fn page_read(self: Pin<&mut PivotHost>, uri: QString, page: i32, result: QString);

        /// One page's picture after `readPagePicture(uri, page, size)`:
        /// `{"source": "file:///..."}` or `{"error": "..."}`.
        #[qsignal]
        #[cxx_name = "pagePictureRead"]
        fn page_picture_read(self: Pin<&mut PivotHost>, uri: QString, page: i32, result: QString);

        /// A program asked to run jobs without showing a window. Answer
        /// with `allowAnswered(token, allowed)`.
        #[qsignal]
        #[cxx_name = "allowRequested"]
        fn allow_requested(self: Pin<&mut PivotHost>, token: i64, app: QString);

        /// The wheel for these files (a JSON list of URIs): petals, the
        /// "More" list, the centre text, or `error` naming a file Pivot
        /// cannot work with.
        #[qinvokable]
        fn wheel(self: &PivotHost, uris: &QString, rtl: bool) -> QString;

        /// The tools wheel for these files: petals with icons, the "More"
        /// list, the centre text, each tool's operation (label, description,
        /// options) under `operations`, and `files` with each name and size;
        /// or `error` naming a file Pivot cannot work with.
        #[qinvokable]
        fn tools(self: &PivotHost, uris: &QString, rtl: bool) -> QString;

        /// Reads the details stored in a file, away from the window's thread;
        /// the answer comes as `metadataRead(uri, result)`.
        #[qinvokable]
        #[cxx_name = "readMetadata"]
        fn read_metadata(self: &PivotHost, uri: &QString);

        /// Finds a picture of a file to draw a box on, away from the
        /// window's thread; the answer comes as `previewRead(uri, result)`.
        #[qinvokable]
        #[cxx_name = "readPreview"]
        fn read_preview(self: &PivotHost, uri: &QString);

        /// Reads how long a video or recording lasts and draws a strip of
        /// it, away from the window's thread; the answer comes as
        /// `timelineRead(uri, result)`.
        #[qinvokable]
        #[cxx_name = "readTimeline"]
        fn read_timeline(self: &PivotHost, uri: &QString);

        /// Counts a PDF's pages and then draws a small picture of each, in
        /// order, away from the window's thread; the answers come as
        /// `pagesRead(uri, result)` and then `pageRead(uri, page, result)`.
        /// A later call stops the pictures of an earlier one.
        #[qinvokable]
        #[cxx_name = "readPages"]
        fn read_pages(self: &PivotHost, uri: &QString);

        /// Draws one page of a PDF (from 1) `size` pixels on its longer
        /// side, away from the window's thread; the answer comes as
        /// `pagePictureRead(uri, page, result)`.
        #[qinvokable]
        #[cxx_name = "readPagePicture"]
        fn read_page_picture(self: &PivotHost, uri: &QString, page: i32, size: i32);

        /// A video's frame at `seconds`, away from the window's thread; the
        /// answer comes as `frameRead(uri, seconds, result)`.
        #[qinvokable]
        #[cxx_name = "readFrame"]
        fn read_frame(self: &PivotHost, uri: &QString, seconds: f64);

        /// Starts a tool with its options (a JSON object, as
        /// job.schema.json `#/$defs/options`); returns the job id, or -1.
        #[qinvokable]
        #[cxx_name = "runWith"]
        fn run_with(
            self: Pin<&mut PivotHost>,
            operation: &QString,
            uris: &QString,
            output_folder: &QString,
            options: &QString,
        ) -> i64;

        /// Starts an operation; returns the job id, or -1 if it did not start.
        /// `output_folder` is a folder URI, or empty for beside each file.
        #[qinvokable]
        fn run(
            self: Pin<&mut PivotHost>,
            operation: &QString,
            uris: &QString,
            output_folder: &QString,
        ) -> i64;

        #[qinvokable]
        fn cancel(self: &PivotHost, id: i64) -> bool;

        /// Drops finished jobs from the list.
        #[qinvokable]
        #[cxx_name = "clearFinished"]
        fn clear_finished(self: Pin<&mut PivotHost>);

        #[qinvokable]
        #[cxx_name = "wheelClosed"]
        fn wheel_closed(self: &PivotHost, token: i64, job: i64);

        #[qinvokable]
        #[cxx_name = "allowAnswered"]
        fn allow_answered(self: &PivotHost, token: i64, allowed: bool);

        /// The window tells whether it is on screen.
        #[qinvokable]
        #[cxx_name = "windowVisible"]
        fn window_visible(self: &PivotHost, visible: bool);

        /// Whether the window should stay hidden at start (D-Bus activation).
        #[qinvokable]
        #[cxx_name = "startsHidden"]
        fn starts_hidden(self: &PivotHost) -> bool;

        /// Whether Shift is held now. During a system drag Qt keeps key
        /// presses to itself, so a host polls this to see a Shift tap.
        #[qinvokable]
        #[cxx_name = "shiftHeld"]
        fn shift_held(self: &PivotHost) -> bool;

        /// An embedding app hands over its look (appearance.schema.json);
        /// Pivot1 clients get it from GetAppearance and AppearanceChanged.
        #[qinvokable]
        #[cxx_name = "setHostAppearance"]
        fn set_host_appearance(self: &PivotHost, json: &QString);

        /// The appearance JSON the D-Bus service would send now.
        #[qinvokable]
        fn appearance(self: &PivotHost) -> QString;

        /// A file size the way the wheel's centre shows it.
        #[qinvokable]
        #[cxx_name = "sizeText"]
        fn size_text(self: &PivotHost, bytes: f64) -> QString;
    }

    impl cxx_qt::Threading for PivotHost {}
    impl cxx_qt::Initialize for PivotHost {}
}

#[derive(Default)]
pub struct PivotHostRust {
    jobs: QString,
    busy: i32,
    list: Vec<JobInfo>,
    /// Finished jobs the person cleared; they stay in the queue for others.
    hidden: Vec<u64>,
}

fn q(text: &str) -> QString {
    QString::from(text)
}

fn uris_of(json: &QString) -> Vec<String> {
    serde_json::from_str(&json.to_string()).unwrap_or_default()
}

impl cxx_qt::Initialize for qobject::PivotHost {
    fn initialize(mut self: Pin<&mut Self>) {
        let queue = host::queue();
        let known: Vec<JobInfo> = queue.jobs();
        self.as_mut().rust_mut().get_mut().list = known;
        self.as_mut().publish();
        let qt = self.qt_thread();
        let events = qt.clone();
        queue.subscribe(move |event| {
            let event = event.clone();
            // The object may be gone; then there is nothing to update.
            let _ = events.queue(move |mut this| this.as_mut().apply(event));
        });
        host::add_sink(Arc::new(Sink(qt)));
    }
}

impl qobject::PivotHost {
    fn apply(mut self: Pin<&mut Self>, event: Event) {
        let finished = match &event {
            Event::Finished(info) => Some(info.clone()),
            _ => None,
        };
        let info = match event {
            Event::Added(i) | Event::Changed(i) | Event::Finished(i) => i,
        };
        {
            let this = self.as_mut().rust_mut();
            let list = &mut this.get_mut().list;
            match list.iter_mut().find(|j| j.id == info.id) {
                Some(j) => *j = info,
                None => list.push(info),
            }
        }
        self.as_mut().publish();
        if let Some(info) = finished {
            let result = info
                .result
                .as_ref()
                .and_then(|r| serde_json::to_string(r).ok())
                .unwrap_or_default();
            self.job_finished(info.id as i64, q(&result));
        }
    }

    fn publish(mut self: Pin<&mut Self>) {
        let (json, busy) = {
            let this = self.as_ref();
            let shown: Vec<&JobInfo> = this
                .list
                .iter()
                .filter(|j| !this.hidden.contains(&j.id))
                .collect();
            let busy = this.list.iter().filter(|j| !j.state.is_finished()).count();
            (
                serde_json::to_string(&shown).unwrap_or_else(|_| "[]".into()),
                busy as i32,
            )
        };
        self.as_mut().set_jobs(q(&json));
        self.set_busy(busy);
    }

    fn wheel(&self, uris: &QString, rtl: bool) -> QString {
        let uris = uris_of(uris);
        let value = match host::fit(&uris) {
            Ok(fit) => {
                let w = wheel::wheel(&fit.operations, rtl);
                serde_json::json!({
                    "petals": w.petals,
                    "more": w.more,
                    "centre": wheel::centre(fit.count, fit.bytes),
                    "count": fit.count,
                })
            }
            Err(file) => serde_json::json!({ "error": file }),
        };
        q(&value.to_string())
    }

    fn tools(&self, uris: &QString, rtl: bool) -> QString {
        let uris = uris_of(uris);
        let value = match host::tools_fit(&uris) {
            Ok(fit) => {
                let w = wheel::wheel(&fit.operations, rtl);
                let files: Vec<_> = uris
                    .iter()
                    .zip(&fit.sizes)
                    .map(|(uri, bytes)| {
                        let path = host::to_path(uri);
                        serde_json::json!({
                            "uri": uri,
                            "name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                            "bytes": bytes,
                            "size": wheel::size(*bytes),
                            "pdf": matches!(
                                pivot_core::format::sniff(&path),
                                Ok(Some(pivot_core::Format::Pdf))
                            ),
                        })
                    })
                    .collect();
                serde_json::json!({
                    "petals": w.petals,
                    "more": w.more,
                    "centre": wheel::centre(fit.count, fit.bytes),
                    "count": fit.count,
                    "bytes": fit.bytes,
                    "size": wheel::size(fit.bytes),
                    "operations": fit.operations,
                    "files": files,
                })
            }
            Err(file) => serde_json::json!({ "error": file }),
        };
        q(&value.to_string())
    }

    fn read_metadata(&self, uri: &QString) {
        let uri = uri.to_string();
        let qt = self.qt_thread();
        let queue = host::queue();
        std::thread::spawn(move || {
            let path = host::to_path(&uri);
            let result = match queue.runner().read_metadata(&path) {
                Ok(fields) => serde_json::json!({ "fields": fields }),
                Err(e) => serde_json::json!({ "error": e.message }),
            };
            // The window may be gone; then nobody is waiting.
            let _ = qt.queue(move |this| this.metadata_read(q(&uri), q(&result.to_string())));
        });
    }

    fn read_preview(&self, uri: &QString) {
        let uri = uri.to_string();
        let qt = self.qt_thread();
        let queue = host::queue();
        std::thread::spawn(move || {
            let path = host::to_path(&uri);
            let result = match queue.runner().preview(&path) {
                Ok(picture) => {
                    serde_json::json!({ "source": pivot_core::uri::from_path(&picture) })
                }
                Err(e) => serde_json::json!({ "error": e.message }),
            };
            let _ = qt.queue(move |this| this.preview_read(q(&uri), q(&result.to_string())));
        });
    }

    fn read_frame(&self, uri: &QString, seconds: f64) {
        let uri = uri.to_string();
        let qt = self.qt_thread();
        let queue = host::queue();
        std::thread::spawn(move || {
            let path = host::to_path(&uri);
            let result = match queue.runner().preview_at(&path, Some(seconds)) {
                Ok(picture) => {
                    serde_json::json!({ "source": pivot_core::uri::from_path(&picture) })
                }
                Err(e) => serde_json::json!({ "error": e.message }),
            };
            let _ = qt.queue(move |this| this.frame_read(q(&uri), seconds, q(&result.to_string())));
        });
    }

    fn read_pages(&self, uri: &QString) {
        use std::sync::atomic::{AtomicU64, Ordering};
        /// Which `readPages` call is the latest; older ones stop drawing.
        static LATEST: AtomicU64 = AtomicU64::new(0);
        /// Pages drawn at most; later ones show only their number.
        const MOST_PICTURES: u32 = 300;
        let call = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
        let uri = uri.to_string();
        let qt = self.qt_thread();
        let queue = host::queue();
        std::thread::spawn(move || {
            let path = host::to_path(&uri);
            let runner = queue.runner();
            let count = runner.page_count(&path);
            let result = match &count {
                Ok(n) => serde_json::json!({ "count": n }),
                Err(e) => serde_json::json!({ "error": e.message }),
            };
            let told = uri.clone();
            let _ = qt.queue(move |this| this.pages_read(q(&told), q(&result.to_string())));
            let Ok(count) = count else { return };
            for page in 1..=count.min(MOST_PICTURES) {
                if LATEST.load(Ordering::SeqCst) != call {
                    return;
                }
                let result = match runner.page_picture(&path, page) {
                    Ok(picture) => {
                        serde_json::json!({ "source": pivot_core::uri::from_path(&picture) })
                    }
                    Err(e) => serde_json::json!({ "error": e.message }),
                };
                let told = uri.clone();
                let _ = qt.queue(move |this| {
                    this.page_read(q(&told), page as i32, q(&result.to_string()))
                });
            }
        });
    }

    fn read_page_picture(&self, uri: &QString, page: i32, size: i32) {
        let uri = uri.to_string();
        let qt = self.qt_thread();
        let queue = host::queue();
        std::thread::spawn(move || {
            let path = host::to_path(&uri);
            let result =
                match queue
                    .runner()
                    .page_picture_at(&path, page.max(1) as u32, size.max(1) as u32)
                {
                    Ok(picture) => {
                        serde_json::json!({ "source": pivot_core::uri::from_path(&picture) })
                    }
                    Err(e) => serde_json::json!({ "error": e.message }),
                };
            let _ =
                qt.queue(move |this| this.page_picture_read(q(&uri), page, q(&result.to_string())));
        });
    }

    fn read_timeline(&self, uri: &QString) {
        let uri = uri.to_string();
        let qt = self.qt_thread();
        let queue = host::queue();
        std::thread::spawn(move || {
            let path = host::to_path(&uri);
            let result = match queue.runner().timeline(&path) {
                Ok(line) => serde_json::json!({
                    "duration": line.duration,
                    "strip": line.strip.as_deref().map(pivot_core::uri::from_path),
                    "video": line.video,
                }),
                Err(e) => serde_json::json!({ "error": e.message }),
            };
            let _ = qt.queue(move |this| this.timeline_read(q(&uri), q(&result.to_string())));
        });
    }

    fn run_with(
        self: Pin<&mut Self>,
        operation: &QString,
        uris: &QString,
        output_folder: &QString,
        options: &QString,
    ) -> i64 {
        let Ok(options) = serde_json::from_str::<pivot_core::tool::Options>(&options.to_string())
        else {
            return -1;
        };
        self.start(operation, uris, output_folder, options)
    }

    fn run(
        self: Pin<&mut Self>,
        operation: &QString,
        uris: &QString,
        output_folder: &QString,
    ) -> i64 {
        self.start(operation, uris, output_folder, Default::default())
    }

    fn start(
        self: Pin<&mut Self>,
        operation: &QString,
        uris: &QString,
        output_folder: &QString,
        options: pivot_core::tool::Options,
    ) -> i64 {
        let Some(operation) = OperationId::parse(&operation.to_string()) else {
            return -1;
        };
        let inputs: Vec<_> = uris_of(uris).iter().map(|u| host::to_path(u)).collect();
        if inputs.is_empty() {
            return -1;
        }
        let folder = output_folder.to_string();
        let request = Request {
            operation,
            inputs,
            output_folder: (!folder.is_empty()).then(|| host::to_path(&folder)),
            replace_original: false,
            options,
        };
        host::queue().start(request) as i64
    }

    fn cancel(&self, id: i64) -> bool {
        u64::try_from(id).is_ok_and(|id| host::queue().cancel(id))
    }

    fn clear_finished(mut self: Pin<&mut Self>) {
        {
            let this = self.as_mut().rust_mut();
            let this = this.get_mut();
            let done: Vec<u64> = this
                .list
                .iter()
                .filter(|j| j.state.is_finished())
                .map(|j| j.id)
                .collect();
            this.hidden.extend(done);
        }
        self.publish();
    }

    fn wheel_closed(&self, token: i64, job: i64) {
        if let Ok(token) = u64::try_from(token) {
            host::answer_wheel(token, u64::try_from(job).ok());
        }
    }

    fn allow_answered(&self, token: i64, allowed: bool) {
        if let Ok(token) = u64::try_from(token) {
            host::answer_allow(token, allowed);
        }
    }

    fn window_visible(&self, visible: bool) {
        host::set_window_visible(visible);
    }

    fn shift_held(&self) -> bool {
        let mods = qobject::keyboard_modifiers_now();
        mods.test_flag(cxx_qt_lib::KeyboardModifier::ShiftModifier)
    }

    fn set_host_appearance(&self, json: &QString) {
        host::set_host_appearance(&json.to_string());
    }

    fn starts_hidden(&self) -> bool {
        host::start_hidden()
    }

    fn appearance(&self) -> QString {
        q(&crate::appearance::current().to_string())
    }

    fn size_text(&self, bytes: f64) -> QString {
        q(&wheel::size(bytes.max(0.0) as u64))
    }
}

/// Requests from D-Bus, sent to this window on the Qt thread.
struct Sink(CxxQtThread<qobject::PivotHost>);

impl UiSink for Sink {
    fn show_wheel(
        &self,
        token: u64,
        uris: &[String],
        point: Option<(i32, i32)>,
        output_folder: &str,
    ) -> bool {
        let uris = serde_json::to_string(uris).unwrap_or_else(|_| "[]".into());
        let (x, y) = point.unwrap_or((-1, -1));
        let folder = output_folder.to_string();
        self.0
            .queue(move |this| this.wheel_requested(token as i64, q(&uris), x, y, q(&folder)))
            .is_ok()
    }

    fn present(&self) -> bool {
        self.0.queue(|this| this.present_requested()).is_ok()
    }

    fn show_drop_target(&self, (x, y): (i32, i32)) -> bool {
        self.0
            .queue(move |this| this.drop_target_requested(x, y))
            .is_ok()
    }

    fn hide_drop_target(&self) -> bool {
        self.0.queue(|this| this.drop_target_dismissed()).is_ok()
    }

    fn ask_allow(&self, token: u64, app: &str) -> bool {
        let app = app.to_string();
        self.0
            .queue(move |this| this.allow_requested(token as i64, q(&app)))
            .is_ok()
    }

    fn show_tools(&self, uris: &[String]) -> bool {
        let uris = serde_json::to_string(uris).unwrap_or_else(|_| "[]".into());
        self.0
            .queue(move |this| this.tools_requested(q(&uris)))
            .is_ok()
    }

    fn show_tool(
        &self,
        token: u64,
        uris: &[String],
        operation: &str,
        output_folder: &str,
        options: &str,
    ) -> bool {
        let uris = serde_json::to_string(uris).unwrap_or_else(|_| "[]".into());
        let (operation, folder, options) = (
            operation.to_string(),
            output_folder.to_string(),
            options.to_string(),
        );
        self.0
            .queue(move |this| {
                this.tool_requested(
                    token as i64,
                    q(&uris),
                    q(&operation),
                    q(&folder),
                    q(&options),
                )
            })
            .is_ok()
    }
}
