// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The conversions Pivot wants to offer, in wheel order. What a machine can
//! actually do is this list narrowed by the engines found there
//! ([`crate::registry`]). Built from the behaviour described in
//! `docs/tangerine-integration/feature-mapping.md`.

use crate::format::Format::{self, *};

const IMAGES: [Format; 7] = [Jpeg, Png, Webp, Heic, Tiff, Avif, Bmp];
const VIDEOS: [Format; 6] = [Mp4, Mov, Mkv, Webm, Avi, Wmv];
const AUDIO: [Format; 8] = [Mp3, M4a, Wav, Flac, Ogg, Opus, Aiff, Wma];
const ARCHIVES: [Format; 3] = [Zip, Tar, TarGz];
const DOCUMENTS: [Format; 7] = [Pdf, Docx, Odt, Md, Html, Epub, Rtf];
const SHEETS: [Format; 5] = [Pdf, Xlsx, Ods, Csv, Tsv];
const SLIDES: [Format; 3] = [Pdf, Pptx, Odp];

/// Targets for `from`, in the order the wheel shows them. Never `from` itself.
pub fn targets(from: Format) -> Vec<Format> {
    let others = |list: &[Format]| {
        list.iter()
            .copied()
            .filter(|t| *t != from)
            .collect::<Vec<_>>()
    };
    match from {
        Jpeg | Png | Webp | Heic | Tiff | Avif | Bmp => others(&IMAGES),
        Svg => vec![Png, Jpeg, Webp, Tiff, Avif],
        Raw => vec![Jpeg, Png, Tiff, Webp, Heic, Avif],
        Gif => others(&VIDEOS),
        Mp4 | Mov | Mkv | Webm | Avi | Wmv => {
            let mut t = others(&VIDEOS);
            t.extend([Gif, Mp3]);
            t
        }
        Mp3 | M4a | Wav | Flac | Ogg | Opus | Aiff | Wma => others(&AUDIO),
        Pdf => vec![Jpeg, Png, Svg, Txt, Md, Docx, Odt, Epub, Html],
        Xlsx | Xls | Ods | Csv | Tsv => others(&SHEETS),
        Pptx | Ppt | Odp => others(&SLIDES),
        Docx | Odt | Rtf | Epub | Md | Html | Doc => {
            let mut t = others(&DOCUMENTS);
            t.push(Txt);
            t
        }
        Zip | Tar | TarGz | Rar => others(&ARCHIVES),
        Srt => vec![Vtt, Txt],
        Vtt => vec![Srt, Txt],
        Txt => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_offers_the_same_format() {
        for f in Format::ALL {
            assert!(!targets(f).contains(&f), "{f:?}");
        }
    }

    #[test]
    fn wheels_stay_within_eight_petals_or_need_more() {
        // Above eight targets the wheel shows seven and a More petal; only
        // a PDF needs it, and its list stays short.
        for f in Format::ALL {
            let n = targets(f).len();
            assert!(n <= 8 || (f == Pdf && n <= 10), "{f:?} has {n}");
        }
    }

    #[test]
    fn video_offers_gif_and_mp3_last() {
        assert_eq!(targets(Mp4), vec![Mov, Mkv, Webm, Avi, Wmv, Gif, Mp3]);
    }
}
