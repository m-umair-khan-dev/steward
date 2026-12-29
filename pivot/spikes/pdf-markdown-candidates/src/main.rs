// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `pdf-markdown-candidates pdf_oxide|unpdf IN.pdf OUT.md`: one library's
//! Markdown of a PDF, each with headings and tables turned on and pictures
//! left out, for the quality review's comparison.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, engine, input, output] = args.as_slice() else {
        eprintln!("usage: pdf-markdown-candidates pdf_oxide|unpdf IN.pdf OUT.md");
        return ExitCode::from(2);
    };
    let markdown = match engine.as_str() {
        "pdf_oxide" => oxide(input),
        "unpdf" => unpdf(input),
        other => Err(format!("no such candidate: {other}")),
    };
    match markdown.and_then(|md| std::fs::write(output, md).map_err(|e| e.to_string())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{engine}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn oxide(input: &str) -> Result<String, String> {
    let doc = pdf_oxide::PdfDocument::open(input).map_err(|e| e.to_string())?;
    let options = pdf_oxide::converters::ConversionOptions {
        detect_headings: true,
        extract_tables: true,
        include_images: false,
        ..Default::default()
    };
    doc.to_markdown_all(&options).map_err(|e| e.to_string())
}

fn unpdf(input: &str) -> Result<String, String> {
    let doc = unpdf::parse_file(input).map_err(|e| e.to_string())?;
    let options = unpdf::render::RenderOptions::default();
    unpdf::render::to_markdown(&doc, &options).map_err(|e| e.to_string())
}
