// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Create PDF: pictures made into one PDF, a page each, in the order
//! given. vips turns each one upright and into a JPEG (no larger than
//! needed for print); Pivot then writes the PDF itself, the JPEGs stored as
//! they are.

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;

use super::{Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, vips};
use crate::format::Format;

pub struct CreatePdf;

const PICTURES: [Format; 7] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
    Format::Tiff,
    Format::Gif,
];

const PAGES: &str = "pages";

/// Longest side kept, in pixels: 300 dpi on an A4 page.
const MOST_PIXELS: u32 = 3508;

/// Page width and height in points, or `None` to follow each picture.
fn page_size(name: &str) -> Option<(f64, f64)> {
    match name {
        "a4" => Some((595.28, 841.89)),
        "letter" => Some((612.0, 792.0)),
        _ => None,
    }
}

impl Tool for CreatePdf {
    fn name(&self) -> &'static str {
        "create-pdf"
    }
    fn label(&self) -> String {
        "Create PDF".into()
    }
    fn short_label(&self) -> String {
        "Create".into()
    }
    fn description(&self) -> String {
        "Makes one PDF of these pictures, a page each, in this order.".into()
    }
    fn icon(&self) -> &'static str {
        "application-pdf"
    }
    fn order(&self) -> i32 {
        14
    }
    fn suffix(&self) -> &'static str {
        "pictures"
    }
    fn output(&self, _from: Format) -> Format {
        Format::Pdf
    }
    fn combines(&self) -> bool {
        true
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if PICTURES.contains(&from) {
            &["vips"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        info.id == "vips"
            && PICTURES.contains(&from)
            && vips::loader(from).is_some_and(|l| info.features.contains(l))
            && info.features.contains("jpegsave")
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        vec![
            OptionSpec::choice(
                "page",
                "Page size",
                &[
                    ("a4", "A4"),
                    ("letter", "US Letter"),
                    ("picture", "The picture's own shape"),
                ],
                "a4",
            ),
            OptionSpec::toggle("margins", "Leave a margin", true),
        ]
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) || facts.inputs.is_empty() {
            return Err(PlanError::Unsupported);
        }
        let page = page_size(
            options
                .get("page")
                .and_then(OptionValue::as_text)
                .unwrap_or("a4"),
        );
        let margins = options
            .get("margins")
            .and_then(OptionValue::as_bool)
            .unwrap_or(true);
        let mut steps = vec![Step::MakeDir(PAGES)];
        for (i, input) in facts.inputs.iter().enumerate() {
            let mut target = paths
                .out_dir
                .join(PAGES)
                .join(format!("{:04}.jpg", i + 1))
                .into_os_string();
            // White behind see-through parts, as on paper.
            target.push("[Q=90,optimize_coding,strip,background=255]");
            steps.push(Step::Run {
                program: info.program.clone(),
                args: vec![
                    "thumbnail".into(),
                    input.as_os_str().to_owned(),
                    target,
                    MOST_PIXELS.to_string().into(),
                    OsString::from("--height"),
                    MOST_PIXELS.to_string().into(),
                    OsString::from("--size"),
                    OsString::from("down"),
                ],
            });
        }
        steps.push(Step::Native(Box::new(move |_input, out| {
            write_pdf(&out.join(PAGES), &out.join("out.pdf"), page, margins)
        })));
        Ok(Plan {
            steps,
            output: Output::File("out.pdf".into()),
        })
    }
}

/// Width, height and colour channels of a baseline or progressive JPEG.
fn jpeg_shape(data: &[u8]) -> Option<(u32, u32, u8)> {
    if data.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    while i + 4 <= data.len() {
        if data[i] != 0xFF {
            return None;
        }
        let marker = data[i + 1];
        let length = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        // Start of frame: SOF0 to SOF15, except DHT, JPG and DAC.
        if (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker) {
            let f = data.get(i + 4..i + 10)?;
            let height = u16::from_be_bytes([f[1], f[2]]) as u32;
            let width = u16::from_be_bytes([f[3], f[4]]) as u32;
            return Some((width, height, f[5]));
        }
        i += 2 + length;
    }
    None
}

/// Writes a PDF with one page per JPEG in `pages`, in name order.
fn write_pdf(
    pages: &Path,
    target: &Path,
    page: Option<(f64, f64)>,
    margins: bool,
) -> io::Result<()> {
    let mut names: Vec<_> = std::fs::read_dir(pages)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jpg"))
        .collect();
    names.sort();
    if names.is_empty() {
        return Err(io::Error::other("no pages were made"));
    }
    let mut pdf: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets: Vec<usize> = Vec::new();
    // Objects: 1 catalog, 2 pages, then per page: page, content, image.
    let count = names.len();
    let page_ids: Vec<usize> = (0..count).map(|i| 3 + i * 3).collect();
    let object = |pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(pdf.len());
        let id = offsets.len();
        pdf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };
    object(&mut pdf, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    object(
        &mut pdf,
        &mut offsets,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {count} >>",
            kids.join(" ")
        )
        .as_bytes(),
    );
    for (i, name) in names.iter().enumerate() {
        let data = std::fs::read(name)?;
        let (w, h, channels) =
            jpeg_shape(&data).ok_or_else(|| io::Error::other("a page is not a JPEG"))?;
        let colours = match channels {
            1 => "/DeviceGray",
            4 => "/DeviceCMYK /Decode [1 0 1 0 1 0 1 0]",
            _ => "/DeviceRGB",
        };
        // The page, then the picture fitted inside it (inside the margin),
        // centred; its own shape: 150 dpi.
        let (pw, ph) = page.map_or((w as f64 * 0.48, h as f64 * 0.48), |(pw, ph)| {
            // Turned to suit the picture.
            if (w > h) != (pw > ph) {
                (ph, pw)
            } else {
                (pw, ph)
            }
        });
        let margin = if margins { pw.min(ph) * 0.06 } else { 0.0 };
        let scale = ((pw - 2.0 * margin) / w as f64).min((ph - 2.0 * margin) / h as f64);
        let (iw, ih) = (w as f64 * scale, h as f64 * scale);
        let (x, y) = ((pw - iw) / 2.0, (ph - ih) / 2.0);
        let page_id = page_ids[i];
        object(
            &mut pdf,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] \
                 /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
                page_id + 2,
                page_id + 1
            )
            .as_bytes(),
        );
        let content = format!("q {iw:.2} 0 0 {ih:.2} {x:.2} {y:.2} cm /Im0 Do Q");
        object(
            &mut pdf,
            &mut offsets,
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .as_bytes(),
        );
        let mut image = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {colours} \
             /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            data.len()
        )
        .into_bytes();
        image.extend_from_slice(&data);
        image.extend_from_slice(b"\nendstream");
        object(&mut pdf, &mut offsets, &image);
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    let mut file = std::fs::File::create(target)?;
    file.write_all(&pdf)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny JPEG header: SOI, then SOF0 for 300 × 200, 3 channels.
    fn header(width: u16, height: u16) -> Vec<u8> {
        let mut d = vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 8,
        ];
        d.extend_from_slice(&height.to_be_bytes());
        d.extend_from_slice(&width.to_be_bytes());
        d.push(3);
        d.extend_from_slice(&[0; 9]);
        d.extend_from_slice(&[0xFF, 0xD9]);
        d
    }

    #[test]
    fn reads_a_jpegs_size_past_other_markers() {
        assert_eq!(jpeg_shape(&header(300, 200)), Some((300, 200, 3)));
        assert_eq!(jpeg_shape(b"not a jpeg"), None);
    }

    #[test]
    fn writes_a_page_per_picture_with_a_working_index() {
        let dir = std::env::temp_dir().join(format!("pivot-pdf-{}", std::process::id()));
        let pages = dir.join(PAGES);
        std::fs::create_dir_all(&pages).unwrap();
        std::fs::write(pages.join("0001.jpg"), header(300, 200)).unwrap();
        std::fs::write(pages.join("0002.jpg"), header(200, 300)).unwrap();
        let out = dir.join("out.pdf");
        write_pdf(&pages, &out, page_size("a4"), true).unwrap();
        let pdf = std::fs::read(&out).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"));
        // The wide picture gets a landscape page.
        assert!(text.contains("/MediaBox [0 0 841.89 595.28]"));
        assert!(text.contains("/MediaBox [0 0 595.28 841.89]"));
        // Every xref offset points at its object.
        let xref = text.rfind("xref\n").unwrap();
        for (i, line) in text[xref..].lines().skip(3).take(8).enumerate() {
            let at: usize = line[..10].parse().unwrap();
            assert!(
                text[at..].starts_with(&format!("{} 0 obj", i + 1)),
                "object {}",
                i + 1
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
