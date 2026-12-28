// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a file is, decided by its content and only then by its name. A file
//! called `photo.jpg` that is really a PNG is a PNG here, so the right engine
//! and the right operations are chosen.

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Formats Pivot can read or write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Heic,
    Avif,
    Tiff,
    Bmp,
    Svg,
    Gif,
    /// A camera's raw picture (DNG, NEF, CR2, CR3, ARW, RAF, ORF, RW2 …).
    /// Read only: it is decoded, never written.
    Raw,
    Mp4,
    Mov,
    Mkv,
    Webm,
    Avi,
    Wmv,
    Mp3,
    M4a,
    Wav,
    Flac,
    Ogg,
    Opus,
    Aiff,
    Wma,
    Pdf,
    Docx,
    Odt,
    Rtf,
    Epub,
    Md,
    Html,
    Doc,
    Xlsx,
    Xls,
    Ods,
    Csv,
    Tsv,
    Pptx,
    Ppt,
    Odp,
    Zip,
    Tar,
    TarGz,
    Rar,
    Srt,
    Vtt,
    Txt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Subtitle,
    Text,
}

impl Format {
    pub const ALL: [Format; 47] = [
        Format::Jpeg,
        Format::Png,
        Format::Webp,
        Format::Heic,
        Format::Avif,
        Format::Tiff,
        Format::Bmp,
        Format::Svg,
        Format::Gif,
        Format::Raw,
        Format::Mp4,
        Format::Mov,
        Format::Mkv,
        Format::Webm,
        Format::Avi,
        Format::Wmv,
        Format::Mp3,
        Format::M4a,
        Format::Wav,
        Format::Flac,
        Format::Ogg,
        Format::Opus,
        Format::Aiff,
        Format::Wma,
        Format::Pdf,
        Format::Docx,
        Format::Odt,
        Format::Rtf,
        Format::Epub,
        Format::Md,
        Format::Html,
        Format::Doc,
        Format::Xlsx,
        Format::Xls,
        Format::Ods,
        Format::Csv,
        Format::Tsv,
        Format::Pptx,
        Format::Ppt,
        Format::Odp,
        Format::Zip,
        Format::Tar,
        Format::TarGz,
        Format::Rar,
        Format::Srt,
        Format::Vtt,
        Format::Txt,
    ];

    /// The extension written on outputs, without the dot.
    pub fn ext(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Heic => "heic",
            Format::Avif => "avif",
            Format::Tiff => "tiff",
            Format::Bmp => "bmp",
            Format::Svg => "svg",
            Format::Gif => "gif",
            Format::Raw => "dng",
            Format::Mp4 => "mp4",
            Format::Mov => "mov",
            Format::Mkv => "mkv",
            Format::Webm => "webm",
            Format::Avi => "avi",
            Format::Wmv => "wmv",
            Format::Mp3 => "mp3",
            Format::M4a => "m4a",
            Format::Wav => "wav",
            Format::Flac => "flac",
            Format::Ogg => "ogg",
            Format::Opus => "opus",
            Format::Aiff => "aiff",
            Format::Wma => "wma",
            Format::Pdf => "pdf",
            Format::Docx => "docx",
            Format::Odt => "odt",
            Format::Rtf => "rtf",
            Format::Epub => "epub",
            Format::Md => "md",
            Format::Html => "html",
            Format::Doc => "doc",
            Format::Xlsx => "xlsx",
            Format::Xls => "xls",
            Format::Ods => "ods",
            Format::Csv => "csv",
            Format::Tsv => "tsv",
            Format::Pptx => "pptx",
            Format::Ppt => "ppt",
            Format::Odp => "odp",
            Format::Zip => "zip",
            Format::Tar => "tar",
            Format::TarGz => "tar.gz",
            Format::Rar => "rar",
            Format::Srt => "srt",
            Format::Vtt => "vtt",
            Format::Txt => "txt",
        }
    }

    /// The content type, as shared-mime-info names it.
    pub fn mime(self) -> &'static str {
        match self {
            Format::Jpeg => "image/jpeg",
            Format::Png => "image/png",
            Format::Webp => "image/webp",
            Format::Heic => "image/heic",
            Format::Avif => "image/avif",
            Format::Tiff => "image/tiff",
            Format::Bmp => "image/bmp",
            Format::Svg => "image/svg+xml",
            Format::Gif => "image/gif",
            // shared-mime-info's parent of every camera's raw type.
            Format::Raw => "image/x-dcraw",
            Format::Mp4 => "video/mp4",
            Format::Mov => "video/quicktime",
            Format::Mkv => "video/x-matroska",
            Format::Webm => "video/webm",
            Format::Avi => "video/x-msvideo",
            Format::Wmv => "video/x-ms-wmv",
            Format::Mp3 => "audio/mpeg",
            Format::M4a => "audio/mp4",
            Format::Wav => "audio/x-wav",
            Format::Flac => "audio/flac",
            Format::Ogg => "audio/ogg",
            Format::Opus => "audio/x-opus+ogg",
            Format::Aiff => "audio/x-aiff",
            Format::Wma => "audio/x-ms-wma",
            Format::Pdf => "application/pdf",
            Format::Docx => {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            Format::Odt => "application/vnd.oasis.opendocument.text",
            Format::Rtf => "application/rtf",
            Format::Epub => "application/epub+zip",
            Format::Md => "text/markdown",
            Format::Html => "text/html",
            Format::Doc => "application/msword",
            Format::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Format::Xls => "application/vnd.ms-excel",
            Format::Ods => "application/vnd.oasis.opendocument.spreadsheet",
            Format::Csv => "text/csv",
            Format::Tsv => "text/tab-separated-values",
            Format::Pptx => {
                "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            }
            Format::Ppt => "application/vnd.ms-powerpoint",
            Format::Odp => "application/vnd.oasis.opendocument.presentation",
            Format::Zip => "application/zip",
            Format::Tar => "application/x-tar",
            Format::TarGz => "application/x-compressed-tar",
            Format::Rar => "application/vnd.rar",
            Format::Srt => "application/x-subrip",
            Format::Vtt => "text/vtt",
            Format::Txt => "text/plain",
        }
    }

    /// The short name shown on a wheel petal.
    pub fn label(self) -> &'static str {
        match self {
            Format::Jpeg => "JPEG",
            Format::TarGz => "TAR.GZ",
            Format::Raw => "RAW",
            Format::Md => "Markdown",
            Format::Txt => "Text",
            other => {
                // Every other label is the extension in capitals.
                const UPPER: [(Format, &str); 42] = [
                    (Format::Png, "PNG"),
                    (Format::Webp, "WebP"),
                    (Format::Heic, "HEIC"),
                    (Format::Avif, "AVIF"),
                    (Format::Tiff, "TIFF"),
                    (Format::Bmp, "BMP"),
                    (Format::Svg, "SVG"),
                    (Format::Gif, "GIF"),
                    (Format::Mp4, "MP4"),
                    (Format::Mov, "MOV"),
                    (Format::Mkv, "MKV"),
                    (Format::Webm, "WebM"),
                    (Format::Avi, "AVI"),
                    (Format::Wmv, "WMV"),
                    (Format::Mp3, "MP3"),
                    (Format::M4a, "M4A"),
                    (Format::Wav, "WAV"),
                    (Format::Flac, "FLAC"),
                    (Format::Ogg, "OGG"),
                    (Format::Opus, "Opus"),
                    (Format::Aiff, "AIFF"),
                    (Format::Wma, "WMA"),
                    (Format::Pdf, "PDF"),
                    (Format::Docx, "DOCX"),
                    (Format::Odt, "ODT"),
                    (Format::Rtf, "RTF"),
                    (Format::Epub, "EPUB"),
                    (Format::Html, "HTML"),
                    (Format::Doc, "DOC"),
                    (Format::Xlsx, "XLSX"),
                    (Format::Xls, "XLS"),
                    (Format::Ods, "ODS"),
                    (Format::Csv, "CSV"),
                    (Format::Tsv, "TSV"),
                    (Format::Pptx, "PPTX"),
                    (Format::Ppt, "PPT"),
                    (Format::Odp, "ODP"),
                    (Format::Zip, "ZIP"),
                    (Format::Tar, "TAR"),
                    (Format::Rar, "RAR"),
                    (Format::Srt, "SRT"),
                    (Format::Vtt, "VTT"),
                ];
                UPPER
                    .iter()
                    .find(|(f, _)| *f == other)
                    .map(|(_, l)| *l)
                    .unwrap_or("?")
            }
        }
    }

    pub fn family(self) -> Family {
        use Format::*;
        match self {
            Jpeg | Png | Webp | Heic | Avif | Tiff | Bmp | Svg | Gif | Raw => Family::Image,
            Mp4 | Mov | Mkv | Webm | Avi | Wmv => Family::Video,
            Mp3 | M4a | Wav | Flac | Ogg | Opus | Aiff | Wma => Family::Audio,
            Pdf | Docx | Odt | Rtf | Epub | Md | Html | Doc => Family::Document,
            Xlsx | Xls | Ods | Csv | Tsv | Pptx | Ppt | Odp => Family::Document,
            Zip | Tar | TarGz | Rar => Family::Archive,
            Srt | Vtt => Family::Subtitle,
            Txt => Family::Text,
        }
    }

    pub fn from_mime(mime: &str) -> Option<Format> {
        Format::ALL.into_iter().find(|f| f.mime() == mime)
    }

    /// A format from a short name a person might type: "jpg", "jpeg", "MP3".
    pub fn from_name(name: &str) -> Option<Format> {
        let name = name.trim_start_matches('.').to_ascii_lowercase();
        match name.as_str() {
            "jpeg" | "jpe" => Some(Format::Jpeg),
            "tif" => Some(Format::Tiff),
            "tgz" => Some(Format::TarGz),
            "aif" => Some(Format::Aiff),
            "text" => Some(Format::Txt),
            "markdown" => Some(Format::Md),
            "htm" => Some(Format::Html),
            "heif" => Some(Format::Heic),
            "raw" => Some(Format::Raw),
            raw if RAW_NAMES.contains(&raw) => Some(Format::Raw),
            other => Format::ALL.into_iter().find(|f| f.ext() == other),
        }
    }
}

/// Extensions of cameras' raw pictures. Most are TIFF inside, so the name
/// tells them from a plain TIFF.
const RAW_NAMES: [&str; 18] = [
    "dng", "nef", "nrw", "cr2", "cr3", "crw", "arw", "srf", "sr2", "orf", "rw2", "raf", "pef",
    "srw", "3fr", "erf", "kdc", "rwl",
];

/// How many bytes of the start of a file are read to tell what it is.
const HEAD: usize = 4096;

/// What the file at `path` is, or `None` when Pivot cannot work with it.
pub fn sniff(path: &Path) -> std::io::Result<Option<Format>> {
    let mut head = Vec::with_capacity(HEAD);
    File::open(path)?.take(HEAD as u64).read_to_end(&mut head)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    Ok(sniff_bytes(&head, &name))
}

/// [`sniff`] on bytes already read. `name` is the lower-case file name, used
/// only where the content cannot decide (ASF audio or video, plain text).
pub fn sniff_bytes(head: &[u8], name: &str) -> Option<Format> {
    let at = |offset: usize, magic: &[u8]| head.get(offset..offset + magic.len()) == Some(magic);
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");

    if at(0, &[0xFF, 0xD8, 0xFF]) {
        return Some(Format::Jpeg);
    }
    if at(0, b"\x89PNG\r\n\x1a\n") {
        return Some(Format::Png);
    }
    if at(0, b"GIF87a") || at(0, b"GIF89a") {
        return Some(Format::Gif);
    }
    if at(0, b"RIFF") {
        if at(8, b"WEBP") {
            return Some(Format::Webp);
        }
        if at(8, b"WAVE") {
            return Some(Format::Wav);
        }
        if at(8, b"AVI ") {
            return Some(Format::Avi);
        }
        return None;
    }
    if at(4, b"ftyp") {
        return iso_media(head);
    }
    // Olympus, Panasonic and Fujifilm mark their raw pictures themselves.
    if at(0, b"IIRO") || at(0, b"IIRS") || at(0, b"MMOR") || at(0, b"IIU\0") {
        return Some(Format::Raw);
    }
    if at(0, b"FUJIFILMCCD-RAW") {
        return Some(Format::Raw);
    }
    if at(0, b"II*\0") || at(0, b"MM\0*") {
        return Some(if RAW_NAMES.contains(&ext) {
            Format::Raw
        } else {
            Format::Tiff
        });
    }
    if at(0, b"BM") && head.len() >= 26 {
        return Some(Format::Bmp);
    }
    if at(0, b"%PDF-") {
        return Some(Format::Pdf);
    }
    if at(0, &[0x1A, 0x45, 0xDF, 0xA3]) {
        let doc = &head[..head.len().min(64)];
        return Some(if contains(doc, b"webm") {
            Format::Webm
        } else {
            Format::Mkv
        });
    }
    if at(
        0,
        &[
            0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62,
            0xCE, 0x6C,
        ],
    ) {
        // ASF holds either; the name is the cheap way to tell.
        return Some(if ext == "wma" {
            Format::Wma
        } else {
            Format::Wmv
        });
    }
    if at(0, b"fLaC") {
        return Some(Format::Flac);
    }
    if at(0, b"OggS") {
        let first_page = &head[..head.len().min(80)];
        return Some(if contains(first_page, b"OpusHead") {
            Format::Opus
        } else {
            Format::Ogg
        });
    }
    if at(0, b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")) {
        return Some(Format::Aiff);
    }
    if at(0, b"ID3") || is_mpeg_audio_frame(head) {
        return Some(Format::Mp3);
    }
    if at(0, b"Rar!\x1a\x07") {
        return Some(Format::Rar);
    }
    if at(0, b"{\\rtf") {
        return Some(Format::Rtf);
    }
    if at(0, b"PK\x03\x04") {
        // OpenDocument and EPUB name themselves in a first, stored file
        // called "mimetype"; Word's documents keep their parts in "word/".
        if at(30, b"mimetype") {
            if at(38, b"application/epub+zip") {
                return Some(Format::Epub);
            }
            for (kind, format) in [
                (&b"text"[..], Format::Odt),
                (b"spreadsheet", Format::Ods),
                (b"presentation", Format::Odp),
            ] {
                let mut name = b"application/vnd.oasis.opendocument.".to_vec();
                name.extend_from_slice(kind);
                if at(38, &name) && head.get(38 + name.len()) != Some(&b'-') {
                    return Some(format);
                }
            }
        }
        let parts = contains(head, b"[Content_Types].xml");
        for (folder, name, format) in [
            (&b"word/"[..], "docx", Format::Docx),
            (b"xl/", "xlsx", Format::Xlsx),
            (b"ppt/", "pptx", Format::Pptx),
        ] {
            if ext == name || (parts && contains(head, folder)) {
                return Some(format);
            }
        }
    }
    if at(0, &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        // Office 97–2003 files share one container; the name tells which.
        return match ext {
            "doc" => Some(Format::Doc),
            "xls" => Some(Format::Xls),
            "ppt" => Some(Format::Ppt),
            _ => None,
        };
    }
    if at(0, b"PK\x03\x04") || at(0, b"PK\x05\x06") {
        // Other office documents and Java archives are zips too, but they
        // are documents to a person, not archives to repack.
        const ZIP_DOCUMENTS: [&str; 10] = [
            "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "jar", "apk", "xpi",
        ];
        return (!ZIP_DOCUMENTS.contains(&ext)).then_some(Format::Zip);
    }
    if at(257, b"ustar") {
        return Some(Format::Tar);
    }
    if at(0, &[0x1F, 0x8B]) {
        // Only gzipped tar archives; a lone .gz file is not offered yet.
        return (name.ends_with(".tar.gz") || name.ends_with(".tgz")).then_some(Format::TarGz);
    }
    text(head, ext)
}

fn iso_media(head: &[u8]) -> Option<Format> {
    let size = u32::from_be_bytes(head.get(0..4)?.try_into().ok()?) as usize;
    let box_end = size.clamp(16, head.len());
    let brand = head.get(8..12)?;
    // The compatible brands follow the minor version.
    let compatible: Vec<&[u8]> = head
        .get(16..box_end)?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| c.as_slice())
        .collect();
    let has = |b: &[u8]| brand == b || compatible.contains(&b);
    if has(b"avif") || has(b"avis") {
        return Some(Format::Avif);
    }
    if has(b"heic") || has(b"heix") || has(b"heim") || has(b"heis") || brand == b"mif1" {
        return Some(Format::Heic);
    }
    if brand == b"crx " {
        return Some(Format::Raw);
    }
    if brand == b"qt  " {
        return Some(Format::Mov);
    }
    if brand == b"M4A " || brand == b"M4B " {
        return Some(Format::M4a);
    }
    Some(Format::Mp4)
}

fn is_mpeg_audio_frame(head: &[u8]) -> bool {
    // Frame sync (11 bits set), MPEG-1 or -2 layer III, a valid bitrate.
    matches!(head, [0xFF, b1, b2, ..] if b1 & 0xE0 == 0xE0
        && (b1 >> 1) & 0b11 == 0b01
        && b2 >> 4 != 0b1111)
}

fn text(head: &[u8], ext: &str) -> Option<Format> {
    // Cut at a character boundary: the head may end inside one.
    let valid = match std::str::from_utf8(head) {
        Ok(s) => s,
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&head[..e.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    if valid.contains('\0') {
        return None;
    }
    let trimmed = valid.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("WEBVTT") {
        return Some(Format::Vtt);
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return Some(Format::Html);
    }
    if lower.starts_with("<svg")
        || ((lower.starts_with("<?xml") || lower.starts_with("<!doctype svg"))
            && lower.contains("<svg"))
    {
        return Some(Format::Svg);
    }
    let mut lines = trimmed.lines().map(str::trim);
    if let (Some(index), Some(times)) = (lines.next(), lines.next())
        && !index.is_empty()
        && index.bytes().all(|b| b.is_ascii_digit())
        && times.contains("-->")
    {
        return Some(Format::Srt);
    }
    match ext {
        "md" | "markdown" => Some(Format::Md),
        "html" | "htm" => Some(Format::Html),
        "csv" => Some(Format::Csv),
        "tsv" | "tab" => Some(Format::Tsv),
        "txt" | "text" | "log" => Some(Format::Txt),
        _ => None,
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ftyp(brand: &[u8; 4], compatible: &[&[u8; 4]]) -> Vec<u8> {
        let size = 16 + 4 * compatible.len();
        let mut v = (size as u32).to_be_bytes().to_vec();
        v.extend_from_slice(b"ftyp");
        v.extend_from_slice(brand);
        v.extend_from_slice(&[0, 0, 0, 0]);
        for c in compatible {
            v.extend_from_slice(*c);
        }
        v.extend_from_slice(&[0; 8]);
        v
    }

    #[test]
    fn images_are_told_by_content_not_name() {
        assert_eq!(
            sniff_bytes(&[0xFF, 0xD8, 0xFF, 0xE0], "x.png"),
            Some(Format::Jpeg)
        );
        assert_eq!(
            sniff_bytes(b"\x89PNG\r\n\x1a\n....", "x.jpg"),
            Some(Format::Png)
        );
        assert_eq!(
            sniff_bytes(b"RIFF\0\0\0\0WEBPVP8 ", "x"),
            Some(Format::Webp)
        );
        assert_eq!(sniff_bytes(b"GIF89a..", "x"), Some(Format::Gif));
        assert_eq!(sniff_bytes(b"II*\0....", "x"), Some(Format::Tiff));
        assert_eq!(sniff_bytes(&b"BM".repeat(20), "x"), Some(Format::Bmp));
    }

    #[test]
    fn camera_raw_pictures() {
        assert_eq!(sniff_bytes(b"II*\0....", "photo.nef"), Some(Format::Raw));
        assert_eq!(
            sniff_bytes(b"MM\0*....", "photo.DNG".to_ascii_lowercase().as_str()),
            Some(Format::Raw)
        );
        assert_eq!(sniff_bytes(b"II*\0....", "scan.tif"), Some(Format::Tiff));
        assert_eq!(sniff_bytes(b"IIRO....", "x"), Some(Format::Raw));
        assert_eq!(sniff_bytes(b"IIU\0....", "x"), Some(Format::Raw));
        assert_eq!(sniff_bytes(b"FUJIFILMCCD-RAW 0201", "x"), Some(Format::Raw));
        assert_eq!(
            sniff_bytes(&ftyp(b"crx ", &[b"isom"]), "x"),
            Some(Format::Raw)
        );
        assert_eq!(Format::from_name("CR2"), Some(Format::Raw));
        assert_eq!(Format::Raw.family(), Family::Image);
    }

    #[test]
    fn iso_media_brands() {
        assert_eq!(
            sniff_bytes(&ftyp(b"heic", &[b"mif1"]), "x"),
            Some(Format::Heic)
        );
        assert_eq!(
            sniff_bytes(&ftyp(b"mif1", &[b"avif", b"miaf"]), "x"),
            Some(Format::Avif)
        );
        assert_eq!(
            sniff_bytes(&ftyp(b"mif1", &[b"heic"]), "x"),
            Some(Format::Heic)
        );
        assert_eq!(sniff_bytes(&ftyp(b"qt  ", &[]), "x"), Some(Format::Mov));
        assert_eq!(
            sniff_bytes(&ftyp(b"M4A ", &[b"isom"]), "x"),
            Some(Format::M4a)
        );
        assert_eq!(
            sniff_bytes(&ftyp(b"isom", &[b"mp41"]), "x"),
            Some(Format::Mp4)
        );
    }

    #[test]
    fn audio_and_video() {
        assert_eq!(sniff_bytes(b"RIFF\0\0\0\0WAVEfmt ", "x"), Some(Format::Wav));
        assert_eq!(sniff_bytes(b"RIFF\0\0\0\0AVI LIST", "x"), Some(Format::Avi));
        assert_eq!(sniff_bytes(b"fLaC\0\0\0\x22", "x"), Some(Format::Flac));
        assert_eq!(sniff_bytes(b"ID3\x04\0\0", "x"), Some(Format::Mp3));
        assert_eq!(
            sniff_bytes(&[0xFF, 0xFB, 0x90, 0x00], "x"),
            Some(Format::Mp3)
        );
        assert_eq!(
            sniff_bytes(b"FORM\0\0\0\0AIFFCOMM", "x"),
            Some(Format::Aiff)
        );
        let mut ogg = b"OggS".to_vec();
        ogg.extend_from_slice(&[0; 24]);
        assert_eq!(sniff_bytes(&ogg, "x"), Some(Format::Ogg));
        ogg.extend_from_slice(b"OpusHead");
        assert_eq!(sniff_bytes(&ogg, "x"), Some(Format::Opus));
        let mut ebml = vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x82, 0x84];
        ebml.extend_from_slice(b"webm");
        assert_eq!(sniff_bytes(&ebml, "x"), Some(Format::Webm));
        ebml.truncate(8);
        ebml.extend_from_slice(b"matroska");
        assert_eq!(sniff_bytes(&ebml, "x"), Some(Format::Mkv));
    }

    #[test]
    fn archives_but_not_office_documents() {
        assert_eq!(sniff_bytes(b"PK\x03\x04....", "a.zip"), Some(Format::Zip));
        assert_eq!(sniff_bytes(b"Rar!\x1a\x07\x01\0", "x"), Some(Format::Rar));
        assert_eq!(
            sniff_bytes(&[0x1F, 0x8B, 8, 0], "a.tar.gz"),
            Some(Format::TarGz)
        );
        assert_eq!(sniff_bytes(&[0x1F, 0x8B, 8, 0], "a.gz"), None);
        let mut tar = vec![0u8; 512];
        tar[257..262].copy_from_slice(b"ustar");
        assert_eq!(sniff_bytes(&tar, "x"), Some(Format::Tar));
    }

    fn zip_named(mimetype: &[u8]) -> Vec<u8> {
        let mut v = b"PK\x03\x04".to_vec();
        v.extend_from_slice(&[0; 26]);
        v.extend_from_slice(b"mimetype");
        v.extend_from_slice(mimetype);
        v
    }

    #[test]
    fn documents() {
        assert_eq!(
            sniff_bytes(&zip_named(b"application/epub+zip"), "x"),
            Some(Format::Epub)
        );
        assert_eq!(
            sniff_bytes(&zip_named(b"application/vnd.oasis.opendocument.text"), "x"),
            Some(Format::Odt)
        );
        assert_eq!(
            sniff_bytes(
                &zip_named(b"application/vnd.oasis.opendocument.text-template"),
                "x.zip"
            ),
            Some(Format::Zip)
        );
        let mut word = b"PK\x03\x04".to_vec();
        word.extend_from_slice(&[0; 26]);
        word.extend_from_slice(b"[Content_Types].xml....word/document.xml");
        assert_eq!(sniff_bytes(&word, "letter"), Some(Format::Docx));
        assert_eq!(
            sniff_bytes(b"PK\x03\x04....", "letter.docx"),
            Some(Format::Docx)
        );
        assert_eq!(
            sniff_bytes(b"PK\x03\x04....", "sheet.xlsx"),
            Some(Format::Xlsx)
        );
        assert_eq!(sniff_bytes(b"PK\x03\x04....", "app.jar"), None);
        assert_eq!(
            sniff_bytes(
                &zip_named(b"application/vnd.oasis.opendocument.spreadsheet"),
                "x"
            ),
            Some(Format::Ods)
        );
        assert_eq!(
            sniff_bytes(
                &zip_named(b"application/vnd.oasis.opendocument.presentation"),
                "x"
            ),
            Some(Format::Odp)
        );
        let ole = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0, 0];
        assert_eq!(sniff_bytes(&ole, "old.doc"), Some(Format::Doc));
        assert_eq!(sniff_bytes(&ole, "old.xls"), Some(Format::Xls));
        assert_eq!(sniff_bytes(&ole, "old.msg"), None);
        assert_eq!(sniff_bytes(b"a,b\n1,2\n", "t.csv"), Some(Format::Csv));
        assert_eq!(sniff_bytes(b"a\tb\n1\t2\n", "t.tsv"), Some(Format::Tsv));
        assert_eq!(sniff_bytes(b"{\\rtf1\\ansi", "x"), Some(Format::Rtf));
        assert_eq!(
            sniff_bytes(b"<!DOCTYPE html>\n<html>", "x"),
            Some(Format::Html)
        );
        assert_eq!(sniff_bytes(b"# Notes", "notes.md"), Some(Format::Md));
        assert_eq!(Format::from_name("markdown"), Some(Format::Md));
    }

    #[test]
    fn text_formats() {
        assert_eq!(
            sniff_bytes(b"WEBVTT\n\n00:01.000 --> 00:02.000\nHi", "x"),
            Some(Format::Vtt)
        );
        assert_eq!(
            sniff_bytes(
                b"\xef\xbb\xbf1\r\n00:00:01,000 --> 00:00:02,000\r\nHi\r\n",
                "x"
            ),
            Some(Format::Srt)
        );
        assert_eq!(
            sniff_bytes(b"<?xml version='1.0'?>\n<svg xmlns=''>", "x"),
            Some(Format::Svg)
        );
        assert_eq!(sniff_bytes(b"hello", "notes.txt"), Some(Format::Txt));
        assert_eq!(sniff_bytes(b"hello", "notes"), None);
        assert_eq!(sniff_bytes(b"%PDF-1.7\n", "x"), Some(Format::Pdf));
    }

    #[test]
    fn names_people_type() {
        assert_eq!(Format::from_name("JPEG"), Some(Format::Jpeg));
        assert_eq!(Format::from_name(".mp3"), Some(Format::Mp3));
        assert_eq!(Format::from_name("tgz"), Some(Format::TarGz));
        assert_eq!(Format::from_name("xlsb"), None);
        assert_eq!(Format::from_name("docx"), Some(Format::Docx));
        for f in Format::ALL {
            assert_eq!(Format::from_mime(f.mime()), Some(f));
            assert_ne!(f.label(), "?");
        }
    }
}
