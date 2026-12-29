// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `pivot-client`: use Pivot from another Rust application.
//!
//! A thin typed wrapper over the Pivot1 D-Bus API
//! (interfaces/io.github.m_umair_khan_dev.Pivot1.xml). It links neither
//! pivot-core, Qt nor Steward; the JSON types below mirror the schemas in
//! `interfaces/`, and the D-Bus contract tests check them against a real
//! Pivot.
//!
//! ```no_run
//! # async fn demo(photo: std::path::PathBuf) -> Result<(), pivot_client::Error> {
//! use pivot_client::{Hints, Input, Pivot, Target};
//! let pivot = Pivot::connect(Target::Default).await?;
//! let ops = pivot.operations_for(&[Input::Path(photo.clone())]).await?;
//! if let Some(op) = ops.iter().find(|o| o.id.0 == "convert:image/jpeg") {
//!     let job = pivot.run(&op.id, vec![Input::Path(photo)], Hints::default()).await?;
//!     let result = job.finished().await?;
//!     println!("{:?}", result.outputs);
//! }
//! # Ok(()) }
//! ```

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::path::PathBuf;

use futures_util::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use zbus::zvariant::{Fd, OwnedObjectPath, Value};

pub const BUS_NAME: &str = "io.github.m_umair_khan_dev.pivot";
pub const PATH: &str = "/io/github/m_umair_khan_dev/pivot";
pub const STEWARD_BUS_NAME: &str = "io.github.m_umair_khan_dev.steward";
pub const STEWARD_PATH: &str = "/io/github/m_umair_khan_dev/steward/Pivot";
const PIVOT1: &str = "io.github.m_umair_khan_dev.Pivot1";
const JOB: &str = "io.github.m_umair_khan_dev.Pivot1.Job";
const ERROR_PREFIX: &str = "io.github.m_umair_khan_dev.Pivot1.Error.";

/// Which host to talk to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The standalone app (started on demand by D-Bus activation). Right
    /// for nearly every client.
    Default,
    /// Pivot inside Steward.
    Steward,
}

#[derive(Debug)]
pub enum Error {
    /// Neither Pivot nor Steward with Pivot is installed.
    NotInstalled,
    /// The host speaks an older minor version than this call needs.
    TooOld {
        have: u32,
        need: u32,
    },
    UnknownOperation(String),
    NotSupported(String),
    EngineMissing(String),
    NotAllowed(String),
    InvalidArgs(String),
    /// Pivot answered with JSON this client does not understand.
    Json(String),
    Bus(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotInstalled => write!(f, "Pivot is not installed"),
            Error::TooOld { have, need } => {
                write!(f, "Pivot speaks Pivot1 version {have}; this needs {need}")
            }
            Error::UnknownOperation(m)
            | Error::NotSupported(m)
            | Error::EngineMissing(m)
            | Error::NotAllowed(m)
            | Error::InvalidArgs(m)
            | Error::Json(m)
            | Error::Bus(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<zbus::Error> for Error {
    fn from(e: zbus::Error) -> Self {
        if let zbus::Error::MethodError(name, message, _) = &e {
            let message = message.clone().unwrap_or_default();
            return match name.as_str() {
                "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner" => Error::NotInstalled,
                n => match n.strip_prefix(ERROR_PREFIX) {
                    Some("UnknownOperation") => Error::UnknownOperation(message),
                    Some("NotSupported") => Error::NotSupported(message),
                    Some("EngineMissing") => Error::EngineMissing(message),
                    Some("NotAllowed") => Error::NotAllowed(message),
                    Some("InvalidArgs") => Error::InvalidArgs(message),
                    _ => Error::Bus(format!("{n}: {message}")),
                },
            };
        }
        Error::Bus(e.to_string())
    }
}

impl From<zbus::fdo::Error> for Error {
    fn from(e: zbus::fdo::Error) -> Self {
        Error::from(zbus::Error::from(e))
    }
}

fn json<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, Error> {
    serde_json::from_str(text).map_err(|e| Error::Json(e.to_string()))
}

/// A stable operation id such as `convert:audio/mpeg`. Never a label.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OperationId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OperationKind {
    Convert,
    Tool,
    Action,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operation {
    pub id: OperationId,
    pub kind: OperationKind,
    pub label: String,
    #[serde(default)]
    pub short_label: Option<String>,
    pub icon: String,
    pub order: i32,
    #[serde(default)]
    pub has_options: bool,
    #[serde(default)]
    pub destructive: bool,
    /// A tool's options, as capabilities.schema.json `#/$defs/option`
    /// describes; empty for conversions.
    #[serde(default)]
    pub options: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeEntry {
    pub mime: String,
    pub min_count: u32,
    pub max_count: Option<u32>,
    pub operations: Vec<Operation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Capabilities {
    pub engines_hash: String,
    pub types: Vec<TypeEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Output {
    pub input: String,
    pub output: String,
    #[serde(default)]
    pub bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    UnsupportedInput,
    EngineMissing,
    EngineFailed,
    NoSpace,
    PermissionDenied,
    Timeout,
    NotAllowed,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(default)]
    pub input: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobResult {
    pub state: JobState,
    pub outputs: Vec<Output>,
    #[serde(default)]
    pub error: Option<JobError>,
}

/// The host's look (appearance.schema.json), kept as JSON: a client picks
/// the roles it draws with and falls back to its own for the rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Appearance(pub serde_json::Value);

impl Appearance {
    pub fn dark(&self) -> bool {
        self.0["dark"].as_bool().unwrap_or(false)
    }
    /// A colour role such as `accent`, as `#rrggbb` or `#rrggbbaa`.
    pub fn color(&self, role: &str) -> Option<&str> {
        self.0["colors"][role].as_str()
    }
}

/// An input. Paths and URIs go through `Run`; descriptors through `RunFds`.
#[derive(Debug)]
pub enum Input {
    Path(PathBuf),
    Uri(String),
    /// For sandboxed callers. `name` is used to name the output.
    Fd {
        fd: OwnedFd,
        name: String,
    },
}

impl Input {
    fn uri(&self) -> Option<String> {
        match self {
            Input::Uri(u) => Some(u.clone()),
            Input::Path(p) => Some(file_uri(p)),
            Input::Fd { .. } => None,
        }
    }
}

/// `/a b.mp3` → `file:///a%20b.mp3`.
pub fn file_uri(path: &std::path::Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[derive(Debug, Default)]
pub struct Hints {
    pub output_folder: Option<PathBuf>,
    /// For `RunFds` from a sandbox: a directory descriptor for the results.
    pub output_fd: Option<OwnedFd>,
    pub preset: Option<String>,
    /// The "options" hint; see job.schema.json `#/$defs/options`.
    pub options: HashMap<String, serde_json::Value>,
    /// Default true. false runs without a window and needs the app allowed once.
    pub interactive: Option<bool>,
    pub replace_original: bool,
    pub point: Option<(i32, i32)>,
    /// xdg-foreign handle of the caller's window.
    pub parent_window: Option<String>,
    pub activation_token: Option<String>,
}

impl Hints {
    fn to_dict(&self) -> HashMap<&'static str, Value<'_>> {
        let mut d: HashMap<&'static str, Value<'_>> = HashMap::new();
        if let Some(f) = &self.output_folder {
            d.insert("output_folder", Value::from(file_uri(f)));
        }
        if let Some(fd) = &self.output_fd {
            d.insert("output_fd", Value::from(Fd::from(fd)));
        }
        if let Some(p) = &self.preset {
            d.insert("preset", Value::from(p.as_str()));
        }
        if !self.options.is_empty() {
            let text = serde_json::to_string(&self.options).unwrap_or_default();
            d.insert("options", Value::from(text));
        }
        if let Some(i) = self.interactive {
            d.insert("interactive", Value::from(i));
        }
        if self.replace_original {
            d.insert("replace_original", Value::from(true));
        }
        if let Some(p) = self.point {
            d.insert("point", Value::from(p));
        }
        if let Some(w) = &self.parent_window {
            d.insert("parent_window", Value::from(w.as_str()));
        }
        if let Some(t) = &self.activation_token {
            d.insert("activation_token", Value::from(t.as_str()));
        }
        d
    }
}

/// A connection to Pivot. Cheap to clone.
#[derive(Clone)]
pub struct Pivot {
    connection: zbus::Connection,
    proxy: zbus::Proxy<'static>,
}

impl Pivot {
    /// Connects to the session bus. Pivot starts on demand (D-Bus
    /// activation); `NotInstalled` comes from the first call if it cannot.
    pub async fn connect(target: Target) -> Result<Self, Error> {
        let connection = zbus::Connection::session().await?;
        Self::on(connection, target).await
    }

    /// Uses a connection the caller already has.
    pub async fn on(connection: zbus::Connection, target: Target) -> Result<Self, Error> {
        let (name, path) = match target {
            Target::Default => (BUS_NAME, PATH),
            Target::Steward => (STEWARD_BUS_NAME, STEWARD_PATH),
        };
        let proxy = zbus::Proxy::new(&connection, name, path, PIVOT1).await?;
        Ok(Pivot { connection, proxy })
    }

    /// Minor version of Pivot1 the host speaks.
    pub async fn version(&self) -> Result<u32, Error> {
        Ok(self.proxy.get_property::<u32>("Version").await?)
    }

    /// "standalone" or "steward".
    pub async fn host(&self) -> Result<String, Error> {
        Ok(self.proxy.get_property::<String>("Host").await?)
    }

    /// Fails with `TooOld` when the host is older than `need`.
    pub async fn require(&self, need: u32) -> Result<(), Error> {
        let have = self.version().await?;
        if have < need {
            return Err(Error::TooOld { have, need });
        }
        Ok(())
    }

    /// The full table. Cache it; refresh on `capabilities_changed` or when
    /// `engines_hash` differs.
    pub async fn capabilities(&self, mime_filter: Option<&str>) -> Result<Capabilities, Error> {
        let text: String = self
            .proxy
            .call("GetCapabilities", &(mime_filter.unwrap_or(""),))
            .await?;
        json(&text)
    }

    /// Operations that fit these exact files, in wheel order.
    pub async fn operations_for(&self, files: &[Input]) -> Result<Vec<Operation>, Error> {
        let uris = uris(files)?;
        let text: String = self.proxy.call("OperationsFor", &(uris,)).await?;
        json(&text)
    }

    /// Starts an operation. Returns at once; follow the job for progress.
    /// Descriptor inputs go through `RunFds`, and then every input must be
    /// a descriptor.
    pub async fn run(
        &self,
        op: &OperationId,
        files: Vec<Input>,
        hints: Hints,
    ) -> Result<Job, Error> {
        let path: OwnedObjectPath = if files.iter().any(|f| matches!(f, Input::Fd { .. })) {
            let mut fds = Vec::new();
            let mut names = Vec::new();
            for f in &files {
                let Input::Fd { fd, name } = f else {
                    return Err(Error::InvalidArgs(
                        "mix of descriptors and paths in one call".into(),
                    ));
                };
                fds.push(Fd::from(fd));
                names.push(name.as_str());
            }
            self.proxy
                .call("RunFds", &(&op.0, fds, names, hints.to_dict()))
                .await?
        } else {
            let uris = uris(&files)?;
            self.proxy
                .call("Run", &(&op.0, uris, hints.to_dict()))
                .await?
        };
        Job::new(&self.connection, self.proxy.destination().to_owned(), path).await
    }

    /// Opens the wheel at `hints.point`. `None` when the person closed it.
    pub async fn show_wheel(&self, files: &[Input], hints: Hints) -> Result<Option<Job>, Error> {
        let uris = uris(files)?;
        let path: OwnedObjectPath = self
            .proxy
            .call("ShowWheel", &(uris, hints.to_dict()))
            .await?;
        if path.as_str() == "/" {
            return Ok(None);
        }
        Job::new(&self.connection, self.proxy.destination().to_owned(), path)
            .await
            .map(Some)
    }

    pub async fn appearance(&self) -> Result<Appearance, Error> {
        let text: String = self.proxy.call("GetAppearance", &()).await?;
        json(&text).map(Appearance)
    }

    pub async fn appearance_changed(&self) -> Result<impl Stream<Item = Appearance>, Error> {
        let stream = self.proxy.receive_signal("AppearanceChanged").await?;
        Ok(stream.filter_map(|m| async move {
            let text: String = m.body().deserialize().ok()?;
            serde_json::from_str(&text).ok().map(Appearance)
        }))
    }

    pub async fn capabilities_changed(&self) -> Result<impl Stream<Item = ()>, Error> {
        let stream = self.proxy.receive_signal("CapabilitiesChanged").await?;
        Ok(stream.map(|_| ()))
    }
}

fn uris(files: &[Input]) -> Result<Vec<String>, Error> {
    files
        .iter()
        .map(|f| {
            f.uri()
                .ok_or_else(|| Error::InvalidArgs("descriptors only work with run()".into()))
        })
        .collect()
}

/// A job Pivot runs.
pub struct Job {
    path: OwnedObjectPath,
    proxy: zbus::Proxy<'static>,
    // Subscribed before the first look at the job, so no signal is missed.
    progress: zbus::proxy::SignalStream<'static>,
    finished: zbus::proxy::SignalStream<'static>,
}

pub enum JobEvent {
    /// `fraction` is None when the engine cannot tell.
    Progress {
        fraction: Option<f64>,
        detail: String,
    },
    Finished(JobResult),
}

impl Job {
    async fn new(
        connection: &zbus::Connection,
        destination: zbus::names::BusName<'static>,
        path: OwnedObjectPath,
    ) -> Result<Self, Error> {
        let proxy: zbus::Proxy<'static> = zbus::proxy::Builder::new(connection)
            .destination(destination)?
            .path(path.clone())?
            .interface(JOB)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await?;
        let progress = proxy.receive_signal("Progress").await?;
        let finished = proxy.receive_signal("Finished").await?;
        Ok(Job {
            path,
            proxy,
            progress,
            finished,
        })
    }

    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    pub async fn cancel(&self) -> Result<(), Error> {
        Ok(self.proxy.call::<_, _, ()>("Cancel", &()).await?)
    }

    /// "queued", "running", "done", "failed" or "cancelled".
    pub async fn state(&self) -> Result<String, Error> {
        Ok(self.proxy.get_property::<String>("State").await?)
    }

    /// 0 to 1, or None while the engine cannot tell.
    pub async fn progress(&self) -> Result<Option<f64>, Error> {
        let p = self.proxy.get_property::<f64>("Progress").await?;
        Ok((p >= 0.0).then_some(p))
    }

    /// The result, once the job has finished.
    pub async fn result(&self) -> Result<Option<JobResult>, Error> {
        let text = self.proxy.get_property::<String>("Result").await?;
        if text.is_empty() {
            return Ok(None);
        }
        json(&text).map(Some)
    }

    /// Progress events, ending with the result.
    pub async fn events(self) -> Result<impl Stream<Item = JobEvent>, Error> {
        let done = self.result().await?;
        let Job {
            progress, finished, ..
        } = self;
        let progress = progress.filter_map(|m| async move {
            let (fraction, detail): (f64, String) = m.body().deserialize().ok()?;
            Some(JobEvent::Progress {
                fraction: (fraction >= 0.0).then_some(fraction),
                detail,
            })
        });
        let finished = finished.filter_map(|m| async move {
            let text: String = m.body().deserialize().ok()?;
            serde_json::from_str(&text).ok().map(JobEvent::Finished)
        });
        let live = futures_util::stream::select(progress, finished.boxed());
        // A job that ended before we looked yields its result and stops.
        let events = match done {
            Some(result) => futures_util::stream::iter([JobEvent::Finished(result)]).left_stream(),
            None => live.right_stream(),
        };
        Ok(events.scan(false, |ended, event| {
            let out = if *ended { None } else { Some(event) };
            if matches!(out, Some(JobEvent::Finished(_))) {
                *ended = true;
            }
            futures_util::future::ready(out)
        }))
    }

    /// Waits for the end.
    pub async fn finished(mut self) -> Result<JobResult, Error> {
        if let Some(result) = self.result().await? {
            return Ok(result);
        }
        match self.finished.next().await {
            Some(m) => {
                let text: String = m.body().deserialize()?;
                json(&text)
            }
            None => Err(Error::Bus("Pivot went away".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_from_pivot_keep_their_kind() {
        let e = |name: &str| {
            Error::from(zbus::Error::MethodError(
                zbus::names::OwnedErrorName::try_from(name).unwrap(),
                Some("why".into()),
                zbus::message::Message::method_call("/", "Ping")
                    .unwrap()
                    .build(&())
                    .unwrap(),
            ))
        };
        assert!(matches!(
            e("io.github.m_umair_khan_dev.Pivot1.Error.NotSupported"),
            Error::NotSupported(m) if m == "why"
        ));
        assert!(matches!(
            e("org.freedesktop.DBus.Error.ServiceUnknown"),
            Error::NotInstalled
        ));
    }

    #[test]
    fn hints_carry_only_what_was_set() {
        let h = Hints {
            interactive: Some(false),
            point: Some((3, 4)),
            ..Hints::default()
        };
        let d = h.to_dict();
        assert_eq!(d.len(), 2);
        assert_eq!(d["interactive"], Value::from(false));
        assert!(Hints::default().to_dict().is_empty());
    }

    #[test]
    fn results_parse_as_pivot_writes_them() {
        let text = r#"{"schema":"pivot.result/1","state":"failed","outputs":[],
            "error":{"code":"engine-missing","message":"no ffmpeg"}}"#;
        let r: JobResult = json(text).unwrap();
        assert_eq!(r.state, JobState::Failed);
        assert_eq!(r.error.unwrap().code, ErrorCode::EngineMissing);
    }

    #[test]
    fn paths_become_file_uris() {
        assert_eq!(
            file_uri(std::path::Path::new("/a b/ü.png")),
            "file:///a%20b/%C3%BC.png"
        );
    }
}
