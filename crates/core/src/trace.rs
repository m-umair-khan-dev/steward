// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Traces for development (ENGINEERING_AUDIT_REPORT): every [`crate::log::busy`]
//! task becomes an OpenTelemetry span, sent to a collector over OTLP/HTTP.
//!
//! Off unless `STEWARD_OTLP` names a collector (for example
//! `http://localhost:4318`, the address `make observe` starts). Without it
//! nothing is recorded, no thread starts and nothing leaves the machine, so
//! it is never a dependency of an installed Steward. Spans are queued and
//! sent in batches from a thread of their own; a collector that is not
//! there costs one failed request a second and drops the batch.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// One finished task.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub trace: String,
    pub id: String,
    pub parent: Option<String>,
    pub name: String,
    pub start_ns: u128,
    pub end_ns: u128,
    pub thread: String,
}

enum Message {
    Span(Span),
    /// Send what is queued now, then answer.
    Flush(Sender<()>),
}

struct Exporter {
    queue: Sender<Message>,
}

fn exporter() -> &'static OnceLock<Option<Mutex<Exporter>>> {
    static EXPORTER: OnceLock<Option<Mutex<Exporter>>> = OnceLock::new();
    &EXPORTER
}

/// Starts the exporter if `STEWARD_OTLP` is set. Called by `log::init`.
pub fn init(service: &str) {
    exporter().get_or_init(|| {
        let endpoint = std::env::var("STEWARD_OTLP").ok()?;
        let endpoint = endpoint.trim().trim_end_matches('/').to_string();
        if endpoint.is_empty() {
            return None;
        }
        let (queue, spans) = mpsc::channel();
        let service = service.to_string();
        std::thread::Builder::new()
            .name("steward-trace".into())
            .spawn(move || send_loop(&endpoint, &service, &spans))
            .ok()?;
        Some(Mutex::new(Exporter { queue }))
    });
}

/// True while spans are being sent somewhere.
pub fn enabled() -> bool {
    exporter().get().is_some_and(Option::is_some)
}

/// Queues a finished span (nothing happens when tracing is off).
pub fn record(span: Span) {
    if let Some(Some(exporter)) = exporter().get()
        && let Ok(e) = exporter.lock()
    {
        let _ = e.queue.send(Message::Span(span));
    }
}

/// Sends the queued spans before the process ends (a batch still waiting
/// was lost with it), waiting at most two seconds.
pub fn flush() {
    if let Some(Some(exporter)) = exporter().get()
        && let Ok(e) = exporter.lock()
    {
        let (done, wait) = mpsc::channel();
        if e.queue.send(Message::Flush(done)).is_ok() {
            drop(e);
            let _ = wait.recv_timeout(Duration::from_secs(2));
        }
    }
}

/// Nanoseconds since 1970, for span times.
pub fn now_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

/// A span id from a task number: unique within the process and, with the
/// process id mixed in, across Steward's processes.
pub fn span_id(task: u64) -> String {
    format!("{:016x}", (u64::from(std::process::id()) << 40) ^ task)
}

/// A new trace id for a task with no parent.
pub fn trace_id(task: u64) -> String {
    format!("{:016x}{}", now_ns() as u64, span_id(task))
}

fn send_loop(endpoint: &str, service: &str, spans: &Receiver<Message>) {
    let url = format!("{endpoint}/v1/traces");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .into();
    let send = |batch: &[Span]| {
        if !batch.is_empty() {
            let _ = agent
                .post(&url)
                .header("Content-Type", "application/json")
                .send(payload(service, batch).to_string());
        }
    };
    loop {
        // Wait for the first message, then gather what arrives within a
        // second; a flush sends at once.
        let mut batch = Vec::new();
        let mut flushed = None;
        match spans.recv() {
            Ok(Message::Span(span)) => batch.push(span),
            Ok(Message::Flush(done)) => flushed = Some(done),
            Err(_) => return,
        }
        let until = std::time::Instant::now() + Duration::from_secs(1);
        while flushed.is_none()
            && let Some(left) = until.checked_duration_since(std::time::Instant::now())
        {
            match spans.recv_timeout(left) {
                Ok(Message::Span(span)) => batch.push(span),
                Ok(Message::Flush(done)) => flushed = Some(done),
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    send(&batch);
                    return;
                }
            }
        }
        send(&batch);
        if let Some(done) = flushed {
            let _ = done.send(());
        }
    }
}

/// The OTLP/HTTP JSON body for `spans` from `service`.
pub fn payload(service: &str, spans: &[Span]) -> Value {
    let spans: Vec<Value> = spans
        .iter()
        .map(|s| {
            let mut span = json!({
                "traceId": s.trace,
                "spanId": s.id,
                "name": s.name,
                "kind": 1,
                "startTimeUnixNano": s.start_ns.to_string(),
                "endTimeUnixNano": s.end_ns.to_string(),
                "attributes": [
                    { "key": "thread.name", "value": { "stringValue": s.thread } }
                ],
            });
            if let Some(parent) = &s.parent {
                span["parentSpanId"] = json!(parent);
            }
            span
        })
        .collect();
    json!({
        "resourceSpans": [{
            "resource": { "attributes": [
                { "key": "service.name", "value": { "stringValue": service } },
                { "key": "service.version", "value": { "stringValue": env!("CARGO_PKG_VERSION") } },
            ]},
            "scopeSpans": [{
                "scope": { "name": "steward.busy" },
                "spans": spans,
            }],
        }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(id: &str, parent: Option<&str>) -> Span {
        Span {
            trace: "0123456789abcdef0123456789abcdef".into(),
            id: id.into(),
            parent: parent.map(String::from),
            name: "refreshing the window".into(),
            start_ns: 1_000,
            end_ns: 2_500,
            thread: "main".into(),
        }
    }

    #[test]
    fn the_payload_is_otlp_json() {
        let body = payload("steward", &[span("aa", None), span("bb", Some("aa"))]);
        let r = &body["resourceSpans"][0];
        assert_eq!(
            r["resource"]["attributes"][0]["value"]["stringValue"],
            "steward"
        );
        let spans = r["scopeSpans"][0]["spans"].as_array().unwrap();
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0]["startTimeUnixNano"], "1000");
        assert_eq!(spans[0]["endTimeUnixNano"], "2500");
        assert!(
            spans[0].get("parentSpanId").is_none(),
            "a root has no parent"
        );
        assert_eq!(spans[1]["parentSpanId"], "aa");
    }

    #[test]
    fn ids_have_the_lengths_otlp_wants() {
        assert_eq!(span_id(7).len(), 16);
        assert_eq!(trace_id(7).len(), 32);
        assert_ne!(span_id(7), span_id(8));
    }

    #[test]
    fn nothing_is_recorded_while_off() {
        // STEWARD_OTLP is not set in the tests: recording is a no-op.
        record(span("cc", None));
        assert!(!enabled() || std::env::var_os("STEWARD_OTLP").is_some());
    }
}
