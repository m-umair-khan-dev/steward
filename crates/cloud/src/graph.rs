// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Microsoft Graph: the shapes of OneDrive items and change lists, and how
//! uploads are cut into pieces. Requests themselves are sent by the daemon.

use serde::Deserialize;

/// Where every request goes.
pub const BASE: &str = "https://graph.microsoft.com/v1.0";

/// Files up to this size are uploaded in one request; larger ones through
/// an upload session.
pub const SIMPLE_UPLOAD_MAX: u64 = 4 * 1024 * 1024;
/// Upload-session pieces must be multiples of this (320 KiB).
pub const CHUNK_UNIT: u64 = 320 * 1024;
/// The piece size Steward uses: 32 units, 10 MiB.
pub const CHUNK: u64 = 32 * CHUNK_UNIT;

/// One file or folder, as OneDrive describes it (the fields Steward uses).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DriveItem {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Changes whenever anything about the item changes.
    #[serde(rename = "eTag", default)]
    pub etag: Option<String>,
    /// Changes when the content changes (files only).
    #[serde(rename = "cTag", default)]
    pub ctag: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub last_modified_date_time: Option<String>,
    #[serde(default)]
    pub parent_reference: Option<ParentReference>,
    #[serde(default)]
    pub file: Option<FileFacet>,
    #[serde(default)]
    pub folder: Option<FolderFacet>,
    /// Present on items deleted since the last change list.
    #[serde(default)]
    pub deleted: Option<serde_json::Value>,
    /// Present on shortcuts to folders shared with you.
    #[serde(default)]
    pub remote_item: Option<serde_json::Value>,
    /// The item's page on onedrive.com ("View online").
    #[serde(default)]
    pub web_url: Option<String>,
    /// The times the client set (uploads keep the file's own time).
    #[serde(default)]
    pub file_system_info: Option<FileSystemInfo>,
    /// Present when someone shared the item (or it is shared by the user).
    #[serde(default)]
    pub shared: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemInfo {
    #[serde(default)]
    pub last_modified_date_time: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParentReference {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub drive_id: Option<String>,
    /// `/drive/root:/Documents/Taxes`, not sent in change lists.
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileFacet {
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub hashes: Option<Hashes>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Hashes {
    /// OneDrive's own checksum, on every account type (see `quickxor`).
    #[serde(default)]
    pub quick_xor_hash: Option<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FolderFacet {
    #[serde(default)]
    pub child_count: Option<u64>,
}

impl DriveItem {
    pub fn is_folder(&self) -> bool {
        self.folder.is_some()
    }
    pub fn is_deleted(&self) -> bool {
        self.deleted.is_some()
    }
    pub fn file_system_mtime(&self) -> Option<&str> {
        self.file_system_info
            .as_ref()?
            .last_modified_date_time
            .as_deref()
    }
    pub fn quick_xor_hash(&self) -> Option<&str> {
        self.file
            .as_ref()?
            .hashes
            .as_ref()?
            .quick_xor_hash
            .as_deref()
    }
}

/// One page of a change list (`GET …/root/delta`). Follow `next_link`
/// until a page carries `delta_link`, then keep that for next time.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct DeltaPage {
    pub value: Vec<DriveItem>,
    #[serde(rename = "@odata.nextLink", default)]
    pub next_link: Option<String>,
    #[serde(rename = "@odata.deltaLink", default)]
    pub delta_link: Option<String>,
}

impl DeltaPage {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

/// The first change list for a drive, or the saved link for the next one.
pub fn delta_url(drive_id: &str, saved: Option<&str>) -> String {
    saved
        .map(str::to_string)
        .unwrap_or_else(|| format!("{BASE}/drives/{drive_id}/root/delta"))
}

/// The byte ranges of an upload session for a file of `size` bytes, each
/// as (first, last) inclusive, as the `Content-Range` header wants them.
pub fn chunks(size: u64) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < size {
        let end = (start + CHUNK).min(size) - 1;
        out.push((start, end));
        start = end + 1;
    }
    out
}

/// The `Content-Range` value for one piece.
pub fn content_range(first: u64, last: u64, size: u64) -> String {
    format!("bytes {first}-{last}/{size}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"{
      "@odata.context": "https://graph.microsoft.com/v1.0/$metadata#Collection(driveItem)",
      "@odata.deltaLink": "https://graph.microsoft.com/v1.0/drives/d1/root/delta?token=abc",
      "value": [
        {"id": "root", "name": "root", "folder": {"childCount": 2},
         "parentReference": {"driveId": "d1"}},
        {"id": "f1", "name": "Taxes 2026.pdf", "eTag": "\"{E1},3\"", "cTag": "\"c:{E1},2\"",
         "size": 593, "lastModifiedDateTime": "2026-11-30T10:00:00Z",
         "parentReference": {"id": "root", "driveId": "d1"},
         "file": {"mimeType": "application/pdf", "hashes": {"quickXorHash": "AAAAAAAAAAAAAAAAAAAAAAAAAAA="}},
         "webUrl": "https://onedrive.live.com/?id=f1"},
        {"id": "gone", "deleted": {"state": "deleted"}, "parentReference": {"id": "root"}}
      ]
    }"#;

    #[test]
    fn change_lists_are_read() {
        let page = DeltaPage::parse(PAGE).unwrap();
        assert_eq!(page.value.len(), 3);
        assert!(page.next_link.is_none());
        assert!(page.delta_link.as_deref().unwrap().ends_with("token=abc"));
        assert!(page.value[0].is_folder());
        let file = &page.value[1];
        assert_eq!(file.size, Some(593));
        assert_eq!(file.quick_xor_hash(), Some("AAAAAAAAAAAAAAAAAAAAAAAAAAA="));
        assert_eq!(
            file.parent_reference.as_ref().unwrap().id.as_deref(),
            Some("root")
        );
        assert!(page.value[2].is_deleted());
        assert!(
            page.value[2].name.is_empty(),
            "deleted items may come without a name"
        );
    }

    #[test]
    fn the_first_delta_starts_at_the_root() {
        assert_eq!(
            delta_url("d1", None),
            "https://graph.microsoft.com/v1.0/drives/d1/root/delta"
        );
        assert_eq!(delta_url("d1", Some("https://x/next")), "https://x/next");
    }

    #[test]
    fn uploads_are_cut_into_320_kib_multiples() {
        assert_eq!(CHUNK % CHUNK_UNIT, 0);
        assert!(chunks(0).is_empty());
        assert_eq!(chunks(1), vec![(0, 0)]);
        let size = CHUNK * 2 + 5;
        let pieces = chunks(size);
        assert_eq!(
            pieces,
            vec![
                (0, CHUNK - 1),
                (CHUNK, 2 * CHUNK - 1),
                (2 * CHUNK, size - 1)
            ]
        );
        assert_eq!(content_range(0, 9, 100), "bytes 0-9/100");
    }
}
