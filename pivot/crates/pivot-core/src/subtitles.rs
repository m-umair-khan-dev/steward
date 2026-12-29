// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! SubRip (`.srt`) and WebVTT (`.vtt`): read either, write either or plain
//! text. Cue timing is kept to the millisecond.

/// One subtitle: start and end in milliseconds, and its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// Reads SRT or WebVTT. Blocks without a valid time line are skipped.
pub fn parse(text: &str) -> Vec<Cue> {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut cues = Vec::new();
    for block in text.split("\n\n") {
        let mut lines = block
            .lines()
            .map(str::trim_end)
            .skip_while(|l| l.trim().is_empty());
        let mut times = None;
        let mut body = Vec::new();
        for line in lines.by_ref() {
            if times.is_none() {
                if let Some(t) = time_line(line) {
                    times = Some(t);
                }
                // A cue number (SRT), a cue id (VTT) or "WEBVTT": skipped.
                continue;
            }
            body.push(line);
        }
        if let Some((start_ms, end_ms)) = times {
            cues.push(Cue {
                start_ms,
                end_ms,
                text: body.join("\n"),
            });
        }
    }
    cues
}

fn time_line(line: &str) -> Option<(u64, u64)> {
    let (a, b) = line.split_once("-->")?;
    // VTT may put cue settings after the end time.
    let b = b.split_whitespace().next()?;
    Some((timestamp(a.trim())?, timestamp(b)?))
}

/// "01:02:03,456", "01:02:03.456" or "02:03.456" in milliseconds.
fn timestamp(t: &str) -> Option<u64> {
    let (clock, ms) = t.rsplit_once([',', '.'])?;
    if ms.len() != 3 {
        return None;
    }
    let ms: u64 = ms.parse().ok()?;
    let parts: Vec<u64> = clock
        .split(':')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (h, m, s) = match parts.as_slice() {
        [h, m, s] => (*h, *m, *s),
        [m, s] => (0, *m, *s),
        _ => return None,
    };
    (m < 60 && s < 60).then_some(((h * 60 + m) * 60 + s) * 1000 + ms)
}

fn clock(ms: u64, sep: char) -> String {
    let (h, rest) = (ms / 3_600_000, ms % 3_600_000);
    let (m, rest) = (rest / 60_000, rest % 60_000);
    format!("{h:02}:{m:02}:{:02}{sep}{:03}", rest / 1000, rest % 1000)
}

pub fn to_srt(cues: &[Cue]) -> String {
    cues.iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "{}\n{} --> {}\n{}\n",
                i + 1,
                clock(c.start_ms, ','),
                clock(c.end_ms, ','),
                c.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn to_vtt(cues: &[Cue]) -> String {
    let mut out = String::from("WEBVTT\n");
    for c in cues {
        out.push_str(&format!(
            "\n{} --> {}\n{}\n",
            clock(c.start_ms, '.'),
            clock(c.end_ms, '.'),
            c.text
        ));
    }
    out
}

/// The words only, one cue per paragraph, without formatting tags.
pub fn to_text(cues: &[Cue]) -> String {
    let mut out = cues
        .iter()
        .map(|c| strip_tags(&c.text))
        .filter(|t| !t.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    out.push('\n');
    out
}

fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '<' => depth += 1,
            '>' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRT: &str = "1\r\n00:00:01,000 --> 00:00:02,500\r\nHello\r\n<i>there</i>\r\n\r\n2\r\n01:00:00,000 --> 01:00:01,001\r\nBye\r\n";

    #[test]
    fn srt_to_vtt_keeps_timing() {
        let cues = parse(SRT);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].start_ms, 1000);
        assert_eq!(cues[1].end_ms, 3_601_001);
        let vtt = to_vtt(&cues);
        assert!(vtt.starts_with("WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nHello\n<i>there</i>\n"));
        assert_eq!(parse(&vtt), cues, "round trip");
        assert_eq!(parse(&to_srt(&cues)), cues);
    }

    #[test]
    fn vtt_with_ids_settings_and_short_times() {
        let vtt =
            "WEBVTT - film\n\nNOTE a comment\n\nintro\n00:01.250 --> 00:03.000 align:start\nHi\n";
        let cues = parse(vtt);
        assert_eq!(
            cues,
            vec![Cue {
                start_ms: 1250,
                end_ms: 3000,
                text: "Hi".into()
            }]
        );
        assert_eq!(to_srt(&cues), "1\n00:00:01,250 --> 00:00:03,000\nHi\n");
    }

    #[test]
    fn text_has_no_tags() {
        assert_eq!(to_text(&parse(SRT)), "Hello\nthere\n\nBye\n");
    }

    #[test]
    fn rejects_bad_times() {
        assert_eq!(timestamp("00:61:00,000"), None);
        assert_eq!(timestamp("00:00:00,0"), None);
        assert!(parse("just words\n\nmore").is_empty());
    }
}
