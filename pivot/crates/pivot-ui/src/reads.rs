// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What Pivot's screens ask about files, as JSON (PX-T03): the wheel's
//! model, the tool window's model, and the readers (details, a preview, a
//! frame, a timeline, pages). Pivot's own window reaches them through
//! `PivotHost`; a host that loads Pivot's screens in its own window
//! (Steward) through Pivot1's `Wheel`, `Tools` and `Read`. The readers
//! block while an engine works: call them off the main thread.

use serde_json::{Value, json};

use crate::{host, wheel};

/// The wheel for these files: its petals, the rest, and the centre's text.
pub fn wheel(uris: &[String], rtl: bool) -> Value {
    match host::fit(uris) {
        Ok(fit) => {
            let w = wheel::wheel(&fit.operations, rtl);
            json!({
                "petals": w.petals,
                "more": w.more,
                "centre": wheel::centre(fit.count, fit.bytes),
                "count": fit.count,
            })
        }
        Err(file) => json!({ "error": file }),
    }
}

/// The tools for these files, with each file's name and size.
pub fn tools(uris: &[String], rtl: bool) -> Value {
    match host::tools_fit(uris) {
        Ok(fit) => {
            let w = wheel::wheel(&fit.operations, rtl);
            let files: Vec<_> = uris
                .iter()
                .zip(&fit.sizes)
                .map(|(uri, bytes)| {
                    let path = host::to_path(uri);
                    json!({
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
            json!({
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
        Err(file) => json!({ "error": file }),
    }
}

/// A picture the engines made, as the screens show it.
fn picture(made: Result<std::path::PathBuf, pivot_core::job::JobError>) -> Value {
    match made {
        Ok(picture) => json!({ "source": pivot_core::uri::from_path(&picture) }),
        Err(e) => json!({ "error": e.message }),
    }
}

/// The details Edit Metadata shows.
pub fn metadata(uri: &str) -> Value {
    match host::queue().runner().read_metadata(&host::to_path(uri)) {
        Ok(fields) => json!({ "fields": fields }),
        Err(e) => json!({ "error": e.message }),
    }
}

/// A picture of the file.
pub fn preview(uri: &str) -> Value {
    picture(host::queue().runner().preview(&host::to_path(uri)))
}

/// A video's frame at `seconds`.
pub fn frame(uri: &str, seconds: f64) -> Value {
    picture(
        host::queue()
            .runner()
            .preview_at(&host::to_path(uri), Some(seconds)),
    )
}

/// How many pages a document has.
pub fn page_count(uri: &str) -> Result<u32, Value> {
    host::queue()
        .runner()
        .page_count(&host::to_path(uri))
        .map_err(|e| json!({ "error": e.message }))
}

/// A page, at the size the page list draws.
pub fn page(uri: &str, page: u32) -> Value {
    picture(
        host::queue()
            .runner()
            .page_picture(&host::to_path(uri), page),
    )
}

/// A page at `size` pixels (the cover, the editor).
pub fn page_picture(uri: &str, page: u32, size: u32) -> Value {
    picture(
        host::queue()
            .runner()
            .page_picture_at(&host::to_path(uri), page.max(1), size.max(1)),
    )
}

/// A sound's or video's length, with a strip of frames for video.
pub fn timeline(uri: &str) -> Value {
    match host::queue().runner().timeline(&host::to_path(uri)) {
        Ok(line) => json!({
            "duration": line.duration,
            "strip": line.strip.as_deref().map(pivot_core::uri::from_path),
            "video": line.video,
        }),
        Err(e) => json!({ "error": e.message }),
    }
}

/// Pivot1's `Read`: `kind` names the reader, `args` its numbers
/// (`seconds`, `page`, `size`). An unknown kind is `None`.
pub fn read(kind: &str, uri: &str, args: &Value) -> Option<Value> {
    let number = |key: &str| args.get(key).and_then(Value::as_f64);
    let whole = |key: &str, default: u32| number(key).map_or(default, |n| n.max(0.0) as u32);
    Some(match kind {
        "metadata" => metadata(uri),
        "preview" => preview(uri),
        "frame" => frame(uri, number("seconds").unwrap_or(0.0)),
        "pages" => match page_count(uri) {
            Ok(count) => json!({ "count": count }),
            Err(error) => error,
        },
        "page" => page(uri, whole("page", 1).max(1)),
        "page-picture" => page_picture(uri, whole("page", 1), whole("size", 1400)),
        "timeline" => timeline(uri),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_reader_is_none() {
        assert!(read("everything", "file:///tmp/x", &json!({})).is_none());
    }
}
