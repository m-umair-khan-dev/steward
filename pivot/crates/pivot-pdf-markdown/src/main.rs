// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `pivot-pdf-markdown IN.pdf OUT.md`: a PDF's text as Markdown, with its
//! headings, lists, tables and links, by pdf_oxide. Pictures are left out.
//!
//! Pivot never reads a PDF itself: it runs this program inside its sandbox,
//! as it runs Poppler or Pandoc, so a broken or hostile PDF meets it there.
//! `--version` names it and pdf_oxide's version, for Pivot's probe.

mod headings;
mod pages;

use std::process::ExitCode;

/// The pdf_oxide version this is built with (kept with Cargo.toml).
const PDF_OXIDE: &str = "0.3.82";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--version") {
        println!(
            "pivot-pdf-markdown {} (pdf_oxide {PDF_OXIDE})",
            env!("CARGO_PKG_VERSION")
        );
        return ExitCode::SUCCESS;
    }
    let [input, output] = args.as_slice() else {
        eprintln!("usage: pivot-pdf-markdown IN.pdf OUT.md");
        return ExitCode::from(2);
    };
    match convert(input).and_then(|md| std::fs::write(output, md).map_err(|e| e.to_string())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Could not read the PDF: {e}");
            ExitCode::FAILURE
        }
    }
}

fn convert(input: &str) -> Result<String, String> {
    let doc = pdf_oxide::PdfDocument::open(input).map_err(|e| e.to_string())?;
    let options = pdf_oxide::converters::ConversionOptions {
        detect_headings: true,
        extract_tables: true,
        include_images: false,
        // Running headers and footers are left out by [`pages::join`],
        // whose rule keeps a cover and table rows.
        strip_running_headers_footers: false,
        ..Default::default()
    };
    let count = doc.page_count().map_err(|e| e.to_string())?;
    // The same Markdown as one thread gives, on as many as there are cores.
    let md = doc
        .to_markdown_all_parallel(&options, 0)
        .map_err(|e| e.to_string())?;
    let text = match pages::split(&md, count) {
        Some(pages) => pages::join(&pages),
        None => md,
    };
    Ok(headings::numbered_headings(&text))
}
