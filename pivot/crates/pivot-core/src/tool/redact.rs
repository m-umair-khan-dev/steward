// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Redact: boxes painted over a picture or a PDF's pages in one solid
//! colour, so what was under them is gone from the copy. Blur is never offered: it can be
//! undone, and a redaction is for what must stay hidden.
//!
//! The picture is turned upright first (the boxes are drawn on what the
//! person sees), each box is rounded outward to whole pixels so no edge
//! of the hidden part is left, and the copy is saved without the details
//! stored in the file: a camera's preview picture inside them would still
//! show what was covered.
//!
//! On a PDF, each page with a box is drawn as a picture at 200 dpi, painted,
//! and put back as a page that holds only that picture: text, drawings and
//! hidden layers under a box cannot survive, because nothing of the old page
//! does. qpdf then builds a new document from the pages, so its details and
//! bookmarks (which may name what was covered) are left behind. Before the
//! result gets its name, pdftotext reads every redacted page of it; if any
//! text is found, the job fails and nothing is saved.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use super::{Cover, Facts, OptionSpec, OptionValue, Options, Tool};
use crate::engine::{EngineInfo, Output, Paths, Plan, PlanError, Step, find_program, vips};
use crate::format::Format;

pub struct Redact;

const PICTURES: [Format; 6] = [
    Format::Jpeg,
    Format::Png,
    Format::Webp,
    Format::Heic,
    Format::Avif,
    Format::Tiff,
];

pub const COVERS: &str = "covers";

/// How finely a redacted PDF page is drawn.
const DPI: f64 = 200.0;
/// Where the redacted pages are made.
const PAGES: &str = "pages";

/// The colours offered, as Tangerine's swatches are: value, label, sRGB.
const COLOURS: [(&str, &str, [u8; 3]); 8] = [
    ("black", "Black", [0, 0, 0]),
    ("white", "White", [255, 255, 255]),
    ("red", "Red", [224, 49, 49]),
    ("orange", "Orange", [247, 103, 7]),
    ("yellow", "Yellow", [250, 204, 21]),
    ("green", "Green", [47, 158, 68]),
    ("blue", "Blue", [28, 126, 214]),
    ("purple", "Purple", [132, 94, 247]),
];

impl Redact {
    fn covers(options: &Options) -> &[Cover] {
        options
            .get(COVERS)
            .and_then(OptionValue::as_covers)
            .unwrap_or(&[])
    }

    fn colour(options: &Options) -> [u8; 3] {
        let name = options
            .get("color")
            .and_then(OptionValue::as_text)
            .unwrap_or("black");
        COLOURS
            .iter()
            .find(|c| c.0 == name)
            .map(|c| c.2)
            .unwrap_or([0, 0, 0])
    }
}

impl Tool for Redact {
    fn name(&self) -> &'static str {
        "redact"
    }
    fn label(&self) -> String {
        "Redact".into()
    }
    fn short_label(&self) -> String {
        "Redact".into()
    }
    fn description(&self) -> String {
        "Covers the parts you mark with a solid colour in a copy, and leaves out the details stored in the file. The original is kept.".into()
    }
    fn icon(&self) -> &'static str {
        "tool:redact"
    }
    fn order(&self) -> i32 {
        9
    }
    fn suffix(&self) -> &'static str {
        "redacted"
    }
    fn output(&self, from: Format) -> Format {
        from
    }
    fn needs_size(&self, from: Format) -> bool {
        PICTURES.contains(&from)
    }
    fn needs_pages(&self, from: Format) -> bool {
        from == Format::Pdf
    }

    fn engines(&self, from: Format) -> &'static [&'static str] {
        if PICTURES.contains(&from) {
            &["vips"]
        } else if from == Format::Pdf {
            &["qpdf"]
        } else {
            &[]
        }
    }

    fn supports(&self, from: Format, info: &EngineInfo) -> bool {
        if from == Format::Pdf {
            return info.id == "qpdf" && pdf_programs().is_some();
        }
        let has = |op: Option<&str>| op.is_some_and(|o| info.features.contains(o));
        info.id == "vips"
            && PICTURES.contains(&from)
            && has(vips::loader(from))
            && has(vips::saver(from))
            && (!matches!(from, Format::Heic | Format::Avif)
                || info.features.contains(&format!("encode:{}", from.ext())))
    }

    fn options(&self, _formats: &[Format]) -> Vec<OptionSpec> {
        let colours: Vec<(&str, &str)> = COLOURS.iter().map(|c| (c.0, c.1)).collect();
        vec![
            OptionSpec::covers(COVERS, "Parts to cover"),
            OptionSpec::choice("color", "Colour", &colours, "black"),
        ]
    }

    fn check(&self, options: &Options) -> Result<(), String> {
        if Self::covers(options).is_empty() {
            return Err("Mark at least one part to cover".into());
        }
        Ok(())
    }

    fn plan(
        &self,
        from: Format,
        info: &EngineInfo,
        options: &Options,
        facts: &Facts,
        paths: &Paths,
    ) -> Result<Plan, PlanError> {
        if !self.supports(from, info) {
            return Err(PlanError::Unsupported);
        }
        if from == Format::Pdf {
            return pdf_plan(info, options, facts, paths);
        }
        let Some((width, height)) = facts.size else {
            return Err(PlanError::Unsupported);
        };
        let covers = Self::covers(options);
        if covers.is_empty() {
            return Err(PlanError::Unsupported);
        }
        let [r, g, b] = Self::colour(options);
        // sRGB, 8 bits, and opaque where covered.
        let ink = if facts.alpha {
            format!("{r} {g} {b} 255")
        } else {
            format!("{r} {g} {b}")
        };

        let upright = paths.out_dir.join("upright.v").into_os_string();
        let canvas = paths.out_dir.join("canvas.v").into_os_string();
        let mut steps = vec![
            run(
                info,
                vec![
                    "autorot".into(),
                    paths.input.as_os_str().to_owned(),
                    upright.clone(),
                ],
            ),
            // One 8-bit sRGB canvas whatever the picture was (grey, 16-bit,
            // CMYK), so the colour means the same everywhere.
            run(
                info,
                vec!["colourspace".into(), upright, canvas.clone(), "srgb".into()],
            ),
        ];
        for cover in covers {
            let (left, top, w, h) = outward(cover, width, height);
            steps.push(run(
                info,
                vec![
                    "draw_rect".into(),
                    canvas.clone(),
                    ink.clone().into(),
                    left.to_string().into(),
                    top.to_string().into(),
                    w.to_string().into(),
                    h.to_string().into(),
                    "--fill".into(),
                ],
            ));
        }
        let name = format!("out.{}", from.ext());
        let mut target = paths.out_dir.join(&name).into_os_string();
        target.push(saver(from, info));
        steps.push(run(info, vec!["copy".into(), canvas, target]));
        Ok(Plan {
            steps,
            output: Output::File(name),
        })
    }
}

/// pdftoppm, pdftotext and vips, which a PDF's redaction also needs.
fn pdf_programs() -> Option<(PathBuf, PathBuf, PathBuf)> {
    Some((
        find_program("pdftoppm")?,
        find_program("pdftotext")?,
        find_program("vips")?,
    ))
}

fn pdf_plan(
    info: &EngineInfo,
    options: &Options,
    facts: &Facts,
    paths: &Paths,
) -> Result<Plan, PlanError> {
    let (pdftoppm, pdftotext, vips) = pdf_programs().ok_or(PlanError::Unsupported)?;
    let mut by_page: BTreeMap<u32, Vec<&Cover>> = BTreeMap::new();
    for cover in Redact::covers(options) {
        by_page
            .entry(cover.page.unwrap_or(1))
            .or_default()
            .push(cover);
    }
    let count = facts.pages.len() as u32;
    if by_page.is_empty() || by_page.keys().any(|p| *p > count) {
        return Err(PlanError::Unsupported);
    }
    let [r, g, b] = Redact::colour(options);
    let ink = format!("{r} {g} {b}");
    let dir = paths.out_dir.join(PAGES);
    let file = |name: String| dir.join(name).into_os_string();
    let mut steps = vec![Step::MakeDir(PAGES)];
    // Each page's size in points and in pixels, for the page made of it.
    let mut made: Vec<(u32, f64, f64, u32, u32)> = Vec::new();
    for (&page, covers) in &by_page {
        let (w_pt, h_pt) = facts.pages[page as usize - 1];
        let px = |pt: f64| ((pt * DPI / 72.0).round() as u32).max(1);
        let (px_w, px_h) = (px(w_pt), px(h_pt));
        made.push((page, w_pt, h_pt, px_w, px_h));
        let n = page.to_string();
        steps.push(Step::Run {
            program: pdftoppm.clone(),
            args: vec![
                "-f".into(),
                n.clone().into(),
                "-l".into(),
                n.clone().into(),
                "-scale-to-x".into(),
                px_w.to_string().into(),
                "-scale-to-y".into(),
                px_h.to_string().into(),
                "-png".into(),
                "-singlefile".into(),
                paths.input.as_os_str().to_owned(),
                file(format!("p{page}")),
            ],
        });
        steps.push(Step::Run {
            program: vips.clone(),
            args: vec![
                "copy".into(),
                file(format!("p{page}.png")),
                file(format!("p{page}.v")),
            ],
        });
        for cover in covers {
            let (left, top, w, h) = outward(cover, px_w, px_h);
            steps.push(Step::Run {
                program: vips.clone(),
                args: vec![
                    "draw_rect".into(),
                    file(format!("p{page}.v")),
                    ink.clone().into(),
                    left.to_string().into(),
                    top.to_string().into(),
                    w.to_string().into(),
                    h.to_string().into(),
                    "--fill".into(),
                ],
            });
        }
        let mut jpeg = file(format!("p{page}.jpg"));
        jpeg.push("[Q=90]");
        steps.push(Step::Run {
            program: vips.clone(),
            args: vec!["copy".into(), file(format!("p{page}.v")), jpeg],
        });
    }
    // Each painted picture as a page of its own.
    let pages_made = made.clone();
    steps.push(Step::Native(Box::new(move |_input, out| {
        for &(page, w_pt, h_pt, px_w, px_h) in &pages_made {
            let dir = out.join(PAGES);
            let jpeg = std::fs::read(dir.join(format!("p{page}.jpg")))?;
            std::fs::write(
                dir.join(format!("p{page}.pdf")),
                picture_page(&jpeg, px_w, px_h, w_pt, h_pt),
            )?;
        }
        Ok(())
    })));
    // The new document: untouched pages copied, redacted ones replaced.
    let input = paths.input.as_os_str().to_owned();
    let mut args: Vec<OsString> = vec!["--empty".into(), "--pages".into()];
    let mut page = 1;
    while page <= count {
        if by_page.contains_key(&page) {
            args.push(file(format!("p{page}.pdf")));
            args.push("1".into());
            page += 1;
        } else {
            let first = page;
            while page <= count && !by_page.contains_key(&page) {
                page += 1;
            }
            args.push(input.clone());
            args.push(format!("{first}-{}", page - 1).into());
        }
    }
    args.push("--".into());
    let assembled = paths.out_dir.join("assembled.pdf").into_os_string();
    args.push(assembled.clone());
    steps.push(Step::Run {
        program: info.program.clone(),
        args,
    });
    // The check: no text on any redacted page of the result.
    for &(page, ..) in &made {
        let n = page.to_string();
        steps.push(Step::Run {
            program: pdftotext.clone(),
            args: vec![
                "-f".into(),
                n.clone().into(),
                "-l".into(),
                n.into(),
                assembled.clone(),
                file(format!("check-{page}.txt")),
            ],
        });
    }
    let checked: Vec<u32> = made.iter().map(|m| m.0).collect();
    steps.push(Step::Native(Box::new(move |_input, out| {
        for page in &checked {
            let text = std::fs::read_to_string(out.join(PAGES).join(format!("check-{page}.txt")))?;
            if !text.trim().is_empty() {
                return Err(std::io::Error::other(format!(
                    "text was still found on page {page} after redacting it, so nothing was saved"
                )));
            }
        }
        std::fs::rename(out.join("assembled.pdf"), out.join("out.pdf"))
    })));
    Ok(Plan {
        steps,
        output: Output::File("out.pdf".into()),
    })
}

/// A one-page PDF showing a JPEG (`px_w` × `px_h` pixels) over the whole
/// page (`w_pt` × `h_pt` points), and nothing else.
fn picture_page(jpeg: &[u8], px_w: u32, px_h: u32, w_pt: f64, h_pt: f64) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w_pt:.3} {h_pt:.3}] \
             /Resources << /XObject << /Im 4 0 R >> >> /Contents 5 0 R >>"
        )
        .into_bytes(),
    ];
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width {px_w} /Height {px_h} /ColorSpace /DeviceRGB \
         /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
        jpeg.len()
    )
    .into_bytes();
    image.extend_from_slice(jpeg);
    image.extend_from_slice(b"\nendstream");
    objects.push(image);
    let draw = format!("q {w_pt:.3} 0 0 {h_pt:.3} 0 0 cm /Im Do Q");
    objects.push(format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).into_bytes());
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

/// The box in whole pixels, its edges moved outward: what is partly
/// covered is covered.
fn outward(cover: &Cover, width: u32, height: u32) -> (u32, u32, u32, u32) {
    let side = |start: f64, length: f64, full: u32| {
        let full_f = f64::from(full);
        let a = (start * full_f).floor().clamp(0.0, full_f - 1.0) as u32;
        let b = ((start + length) * full_f).ceil().clamp(0.0, full_f) as u32;
        (a, b.max(a + 1) - a)
    };
    let (left, w) = side(cover.x, cover.w, width);
    let (top, h) = side(cover.y, cover.h, height);
    (left, top, w, h)
}

/// Good quality, and no stored details: nothing but the colour profile is
/// kept (vips 8.15 has `keep`; older versions strip the profile too).
fn saver(from: Format, info: &EngineInfo) -> String {
    let quality = match from {
        Format::Jpeg => "Q=92,optimize_coding,",
        Format::Webp => "Q=92,",
        Format::Heic | Format::Avif => "Q=75,",
        Format::Png => "compression=6,",
        _ => "",
    };
    let keep = if vips::at_least(info, 8, 15) {
        "keep=icc"
    } else {
        "strip"
    };
    format!("[{quality}{keep}]")
}

fn run(info: &EngineInfo, args: Vec<OsString>) -> Step {
    Step::Run {
        program: info.program.clone(),
        args,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(x: f64, y: f64, w: f64, h: f64) -> Cover {
        Cover {
            x,
            y,
            w,
            h,
            start: None,
            end: None,
            page: None,
        }
    }

    #[test]
    fn a_box_is_rounded_outward_to_whole_pixels() {
        // 10.5 → 10 and 20.2 → 21 across 100 pixels.
        assert_eq!(
            outward(&cover(0.105, 0.0, 0.097, 1.0), 100, 50),
            (10, 0, 11, 50)
        );
        // Never empty, never past the edge.
        assert_eq!(
            outward(&cover(0.999, 0.999, 0.001, 0.001), 100, 100),
            (99, 99, 1, 1)
        );
    }

    #[test]
    fn blur_is_never_a_choice() {
        let options = Redact.options(&[Format::Jpeg]);
        let colour = options.iter().find(|o| o.key == "color").unwrap();
        let text = serde_json::to_string(colour).unwrap().to_lowercase();
        assert!(!text.contains("blur") && !text.contains("pixel"), "{text}");
    }
}
