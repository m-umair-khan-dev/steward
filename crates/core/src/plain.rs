// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plain-language search, step 1 (P13-T04, ADR 0019): a query such as
//! "pdf from last week bigger than 1 MB" read as filters, with no model and
//! nothing leaving the computer.
//!
//! The reader knows every language Steward ships (English, German, Spanish,
//! French, Japanese, Chinese) at once, so it does not depend on the UI
//! language. It is careful: a query in which it understands nothing is
//! searched exactly as typed, and a year or month counts as a date only
//! after a word like "in" or "since" (or with 年/月), so "report 2024" is
//! still a name.

use crate::Kind;

/// What a query asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plain {
    /// The words left to match against names (the whole query if nothing
    /// was understood).
    pub words: String,
    pub kind: Option<Kind>,
    /// Changed at or after (Unix seconds).
    pub after: Option<i64>,
    /// Changed before (Unix seconds).
    pub before: Option<i64>,
    /// Files of at least this many bytes.
    pub min_size: Option<u64>,
    /// Files of at most this many bytes.
    pub max_size: Option<u64>,
    /// What was understood, in order, for the window to show.
    pub understood: Vec<Understood>,
}

impl Plain {
    /// True if any filter was read.
    pub fn filters(&self) -> bool {
        !self.understood.is_empty()
    }

    /// True if an item with these facts passes the filters.
    pub fn accepts(&self, kind: &str, is_dir: bool, size: u64, mtime: i64) -> bool {
        self.kind.is_none_or(|k| k.id() == kind)
            && self.after.is_none_or(|t| mtime >= t)
            && self.before.is_none_or(|t| mtime < t)
            && self.min_size.is_none_or(|s| !is_dir && size >= s)
            && self.max_size.is_none_or(|s| !is_dir && size <= s)
    }
}

/// One understood part, for the "Understood as" line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Understood {
    Kind(Kind),
    Period(Period),
    /// A month (1 to 12) of a year.
    Month(i32, u32),
    Year(i32),
    /// "since" a month or a year: (year, month or 0).
    Since(i32, u32),
    AtLeast(u64),
    AtMost(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Today,
    Yesterday,
    ThisWeek,
    /// The last seven days.
    LastWeek,
    ThisMonth,
    /// The calendar month before this one.
    LastMonth,
    ThisYear,
    LastYear,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok {
    Kind(Kind),
    Period(Period),
    More,
    Less,
    /// "in", "from": a date follows.
    In,
    /// "since": a start date follows.
    Since,
    MonthName(u32),
    /// Dropped once anything else is understood ("files", "my", "the").
    Filler,
}

/// Every phrase the reader knows, in all six languages.
const PHRASES: &[(&str, Tok)] = &[
    // --- kinds ---
    ("pdf", Tok::Kind(Kind::Pdfs)),
    ("pdfs", Tok::Kind(Kind::Pdfs)),
    ("photo", Tok::Kind(Kind::Images)),
    ("photos", Tok::Kind(Kind::Images)),
    ("picture", Tok::Kind(Kind::Images)),
    ("pictures", Tok::Kind(Kind::Images)),
    ("image", Tok::Kind(Kind::Images)),
    ("images", Tok::Kind(Kind::Images)),
    ("video", Tok::Kind(Kind::Videos)),
    ("videos", Tok::Kind(Kind::Videos)),
    ("movie", Tok::Kind(Kind::Videos)),
    ("movies", Tok::Kind(Kind::Videos)),
    ("music", Tok::Kind(Kind::Audio)),
    ("song", Tok::Kind(Kind::Audio)),
    ("songs", Tok::Kind(Kind::Audio)),
    ("audio", Tok::Kind(Kind::Audio)),
    ("document", Tok::Kind(Kind::Documents)),
    ("documents", Tok::Kind(Kind::Documents)),
    ("archive", Tok::Kind(Kind::Archives)),
    ("archives", Tok::Kind(Kind::Archives)),
    ("folder", Tok::Kind(Kind::Folder)),
    ("folders", Tok::Kind(Kind::Folder)),
    ("installer", Tok::Kind(Kind::Installers)),
    ("installers", Tok::Kind(Kind::Installers)),
    ("foto", Tok::Kind(Kind::Images)),
    ("fotos", Tok::Kind(Kind::Images)),
    ("bild", Tok::Kind(Kind::Images)),
    ("bilder", Tok::Kind(Kind::Images)),
    ("film", Tok::Kind(Kind::Videos)),
    ("filme", Tok::Kind(Kind::Videos)),
    ("musik", Tok::Kind(Kind::Audio)),
    ("lied", Tok::Kind(Kind::Audio)),
    ("lieder", Tok::Kind(Kind::Audio)),
    ("dokument", Tok::Kind(Kind::Documents)),
    ("dokumente", Tok::Kind(Kind::Documents)),
    ("archiv", Tok::Kind(Kind::Archives)),
    ("archive", Tok::Kind(Kind::Archives)),
    ("ordner", Tok::Kind(Kind::Folder)),
    ("imagen", Tok::Kind(Kind::Images)),
    ("imágenes", Tok::Kind(Kind::Images)),
    ("vídeo", Tok::Kind(Kind::Videos)),
    ("vídeos", Tok::Kind(Kind::Videos)),
    ("película", Tok::Kind(Kind::Videos)),
    ("películas", Tok::Kind(Kind::Videos)),
    ("música", Tok::Kind(Kind::Audio)),
    ("canción", Tok::Kind(Kind::Audio)),
    ("canciones", Tok::Kind(Kind::Audio)),
    ("documento", Tok::Kind(Kind::Documents)),
    ("documentos", Tok::Kind(Kind::Documents)),
    ("comprimido", Tok::Kind(Kind::Archives)),
    ("comprimidos", Tok::Kind(Kind::Archives)),
    ("carpeta", Tok::Kind(Kind::Folder)),
    ("carpetas", Tok::Kind(Kind::Folder)),
    ("vidéo", Tok::Kind(Kind::Videos)),
    ("vidéos", Tok::Kind(Kind::Videos)),
    ("films", Tok::Kind(Kind::Videos)),
    ("musique", Tok::Kind(Kind::Audio)),
    ("chanson", Tok::Kind(Kind::Audio)),
    ("chansons", Tok::Kind(Kind::Audio)),
    ("dossier", Tok::Kind(Kind::Folder)),
    ("dossiers", Tok::Kind(Kind::Folder)),
    ("写真", Tok::Kind(Kind::Images)),
    ("画像", Tok::Kind(Kind::Images)),
    ("動画", Tok::Kind(Kind::Videos)),
    ("ビデオ", Tok::Kind(Kind::Videos)),
    ("音楽", Tok::Kind(Kind::Audio)),
    ("文書", Tok::Kind(Kind::Documents)),
    ("ドキュメント", Tok::Kind(Kind::Documents)),
    ("アーカイブ", Tok::Kind(Kind::Archives)),
    ("フォルダー", Tok::Kind(Kind::Folder)),
    ("フォルダ", Tok::Kind(Kind::Folder)),
    ("照片", Tok::Kind(Kind::Images)),
    ("图片", Tok::Kind(Kind::Images)),
    ("视频", Tok::Kind(Kind::Videos)),
    ("音乐", Tok::Kind(Kind::Audio)),
    ("歌曲", Tok::Kind(Kind::Audio)),
    ("文档", Tok::Kind(Kind::Documents)),
    ("压缩包", Tok::Kind(Kind::Archives)),
    ("文件夹", Tok::Kind(Kind::Folder)),
    // --- periods ---
    ("today", Tok::Period(Period::Today)),
    ("yesterday", Tok::Period(Period::Yesterday)),
    ("this week", Tok::Period(Period::ThisWeek)),
    ("last week", Tok::Period(Period::LastWeek)),
    ("past week", Tok::Period(Period::LastWeek)),
    ("this month", Tok::Period(Period::ThisMonth)),
    ("last month", Tok::Period(Period::LastMonth)),
    ("this year", Tok::Period(Period::ThisYear)),
    ("last year", Tok::Period(Period::LastYear)),
    ("heute", Tok::Period(Period::Today)),
    ("gestern", Tok::Period(Period::Yesterday)),
    ("diese woche", Tok::Period(Period::ThisWeek)),
    ("letzte woche", Tok::Period(Period::LastWeek)),
    ("letzter woche", Tok::Period(Period::LastWeek)),
    ("vergangene woche", Tok::Period(Period::LastWeek)),
    ("diesen monat", Tok::Period(Period::ThisMonth)),
    ("diesem monat", Tok::Period(Period::ThisMonth)),
    ("letzten monat", Tok::Period(Period::LastMonth)),
    ("letztem monat", Tok::Period(Period::LastMonth)),
    ("vergangenen monat", Tok::Period(Period::LastMonth)),
    ("dieses jahr", Tok::Period(Period::ThisYear)),
    ("diesem jahr", Tok::Period(Period::ThisYear)),
    ("letztes jahr", Tok::Period(Period::LastYear)),
    ("letztem jahr", Tok::Period(Period::LastYear)),
    ("vergangenes jahr", Tok::Period(Period::LastYear)),
    ("hoy", Tok::Period(Period::Today)),
    ("ayer", Tok::Period(Period::Yesterday)),
    ("esta semana", Tok::Period(Period::ThisWeek)),
    ("la semana pasada", Tok::Period(Period::LastWeek)),
    ("semana pasada", Tok::Period(Period::LastWeek)),
    ("este mes", Tok::Period(Period::ThisMonth)),
    ("el mes pasado", Tok::Period(Period::LastMonth)),
    ("mes pasado", Tok::Period(Period::LastMonth)),
    ("este año", Tok::Period(Period::ThisYear)),
    ("el año pasado", Tok::Period(Period::LastYear)),
    ("año pasado", Tok::Period(Period::LastYear)),
    ("aujourd'hui", Tok::Period(Period::Today)),
    ("aujourd’hui", Tok::Period(Period::Today)),
    ("hier", Tok::Period(Period::Yesterday)),
    ("cette semaine", Tok::Period(Period::ThisWeek)),
    ("la semaine dernière", Tok::Period(Period::LastWeek)),
    ("semaine dernière", Tok::Period(Period::LastWeek)),
    ("ce mois-ci", Tok::Period(Period::ThisMonth)),
    ("ce mois", Tok::Period(Period::ThisMonth)),
    ("le mois dernier", Tok::Period(Period::LastMonth)),
    ("mois dernier", Tok::Period(Period::LastMonth)),
    ("cette année", Tok::Period(Period::ThisYear)),
    ("l'année dernière", Tok::Period(Period::LastYear)),
    ("l’année dernière", Tok::Period(Period::LastYear)),
    ("année dernière", Tok::Period(Period::LastYear)),
    ("今日", Tok::Period(Period::Today)),
    ("昨日", Tok::Period(Period::Yesterday)),
    ("今週", Tok::Period(Period::ThisWeek)),
    ("先週", Tok::Period(Period::LastWeek)),
    ("今月", Tok::Period(Period::ThisMonth)),
    ("先月", Tok::Period(Period::LastMonth)),
    ("今年", Tok::Period(Period::ThisYear)),
    ("去年", Tok::Period(Period::LastYear)),
    ("昨年", Tok::Period(Period::LastYear)),
    ("今天", Tok::Period(Period::Today)),
    ("昨天", Tok::Period(Period::Yesterday)),
    ("本周", Tok::Period(Period::ThisWeek)),
    ("这周", Tok::Period(Period::ThisWeek)),
    ("上周", Tok::Period(Period::LastWeek)),
    ("本月", Tok::Period(Period::ThisMonth)),
    ("这个月", Tok::Period(Period::ThisMonth)),
    ("上个月", Tok::Period(Period::LastMonth)),
    ("上月", Tok::Period(Period::LastMonth)),
    // --- sizes ---
    ("bigger than", Tok::More),
    ("larger than", Tok::More),
    ("more than", Tok::More),
    ("over", Tok::More),
    ("above", Tok::More),
    (">", Tok::More),
    (">=", Tok::More),
    ("smaller than", Tok::Less),
    ("less than", Tok::Less),
    ("under", Tok::Less),
    ("below", Tok::Less),
    ("<", Tok::Less),
    ("<=", Tok::Less),
    ("größer als", Tok::More),
    ("mehr als", Tok::More),
    ("über", Tok::More),
    ("kleiner als", Tok::Less),
    ("weniger als", Tok::Less),
    ("unter", Tok::Less),
    ("más grande que", Tok::More),
    ("más grandes que", Tok::More),
    ("mayor que", Tok::More),
    ("mayores que", Tok::More),
    ("más de", Tok::More),
    ("más pequeño que", Tok::Less),
    ("más pequeños que", Tok::Less),
    ("menor que", Tok::Less),
    ("menores que", Tok::Less),
    ("menos de", Tok::Less),
    ("plus grand que", Tok::More),
    ("plus grands que", Tok::More),
    ("plus gros que", Tok::More),
    ("plus de", Tok::More),
    ("supérieur à", Tok::More),
    ("plus petit que", Tok::Less),
    ("plus petits que", Tok::Less),
    ("moins de", Tok::Less),
    ("inférieur à", Tok::Less),
    ("以上", Tok::More),
    ("より大きい", Tok::More),
    ("超", Tok::More),
    ("以下", Tok::Less),
    ("未満", Tok::Less),
    ("より小さい", Tok::Less),
    ("大于", Tok::More),
    ("超过", Tok::More),
    ("小于", Tok::Less),
    ("少于", Tok::Less),
    // --- dates ---
    ("in", Tok::In),
    ("from", Tok::In),
    ("during", Tok::In),
    ("since", Tok::Since),
    ("im", Tok::In),
    ("aus", Tok::In),
    ("von", Tok::In),
    ("seit", Tok::Since),
    ("en", Tok::In),
    ("de", Tok::In),
    ("del", Tok::In),
    ("desde", Tok::Since),
    ("du", Tok::In),
    ("depuis", Tok::Since),
    ("january", Tok::MonthName(1)),
    ("february", Tok::MonthName(2)),
    ("march", Tok::MonthName(3)),
    ("april", Tok::MonthName(4)),
    ("may", Tok::MonthName(5)),
    ("june", Tok::MonthName(6)),
    ("july", Tok::MonthName(7)),
    ("august", Tok::MonthName(8)),
    ("september", Tok::MonthName(9)),
    ("october", Tok::MonthName(10)),
    ("november", Tok::MonthName(11)),
    ("december", Tok::MonthName(12)),
    ("januar", Tok::MonthName(1)),
    ("februar", Tok::MonthName(2)),
    ("märz", Tok::MonthName(3)),
    ("mai", Tok::MonthName(5)),
    ("juni", Tok::MonthName(6)),
    ("juli", Tok::MonthName(7)),
    ("oktober", Tok::MonthName(10)),
    ("dezember", Tok::MonthName(12)),
    ("enero", Tok::MonthName(1)),
    ("febrero", Tok::MonthName(2)),
    ("marzo", Tok::MonthName(3)),
    ("abril", Tok::MonthName(4)),
    ("mayo", Tok::MonthName(5)),
    ("junio", Tok::MonthName(6)),
    ("julio", Tok::MonthName(7)),
    ("agosto", Tok::MonthName(8)),
    ("septiembre", Tok::MonthName(9)),
    ("octubre", Tok::MonthName(10)),
    ("noviembre", Tok::MonthName(11)),
    ("diciembre", Tok::MonthName(12)),
    ("janvier", Tok::MonthName(1)),
    ("février", Tok::MonthName(2)),
    ("mars", Tok::MonthName(3)),
    ("avril", Tok::MonthName(4)),
    ("juin", Tok::MonthName(6)),
    ("juillet", Tok::MonthName(7)),
    ("août", Tok::MonthName(8)),
    ("septembre", Tok::MonthName(9)),
    ("octobre", Tok::MonthName(10)),
    ("novembre", Tok::MonthName(11)),
    ("décembre", Tok::MonthName(12)),
    // --- fillers ---
    ("files", Tok::Filler),
    ("file", Tok::Filler),
    ("my", Tok::Filler),
    ("the", Tok::Filler),
    ("all", Tok::Filler),
    ("of", Tok::Filler),
    ("with", Tok::Filler),
    ("and", Tok::Filler),
    ("show", Tok::Filler),
    ("find", Tok::Filler),
    ("me", Tok::Filler),
    ("that", Tok::Filler),
    ("are", Tok::Filler),
    ("dateien", Tok::Filler),
    ("datei", Tok::Filler),
    ("meine", Tok::Filler),
    ("der", Tok::Filler),
    ("die", Tok::Filler),
    ("das", Tok::Filler),
    ("den", Tok::Filler),
    ("mit", Tok::Filler),
    ("und", Tok::Filler),
    ("alle", Tok::Filler),
    ("archivos", Tok::Filler),
    ("archivo", Tok::Filler),
    ("mis", Tok::Filler),
    ("la", Tok::Filler),
    ("el", Tok::Filler),
    ("los", Tok::Filler),
    ("las", Tok::Filler),
    ("con", Tok::Filler),
    ("y", Tok::Filler),
    ("todos", Tok::Filler),
    ("fichiers", Tok::Filler),
    ("fichier", Tok::Filler),
    ("mes", Tok::Filler),
    ("le", Tok::Filler),
    ("les", Tok::Filler),
    ("des", Tok::Filler),
    ("avec", Tok::Filler),
    ("et", Tok::Filler),
    ("tous", Tok::Filler),
    ("ファイル", Tok::Filler),
    ("の", Tok::Filler),
    ("から", Tok::Filler),
    ("で", Tok::Filler),
    ("を", Tok::Filler),
    ("は", Tok::Filler),
    ("文件", Tok::Filler),
    ("的", Tok::Filler),
    ("从", Tok::Filler),
];

/// Units, longest first where one starts another.
const UNITS: &[(&str, u64)] = &[
    ("bytes", 1),
    ("byte", 1),
    ("octets", 1),
    ("b", 1),
    ("kib", 1 << 10),
    ("kb", 1000),
    ("ko", 1000),
    ("mib", 1 << 20),
    ("mb", 1_000_000),
    ("mo", 1_000_000),
    ("gib", 1 << 30),
    ("gb", 1_000_000_000),
    ("go", 1_000_000_000),
    ("tb", 1_000_000_000_000),
];

#[derive(Debug, Clone, PartialEq)]
enum Part {
    Tok(Tok),
    Size(u64),
    /// A number with 年 (year) or 月 (month).
    YearNum(i32),
    MonthNum(u32),
    Number(i64),
    Word(String),
}

/// Reads `query` as of `now` (local time).
pub fn read(query: &str, now: &glib::DateTime) -> Plain {
    let parts = tokens(query);
    let mut plain = Plain::default();
    let mut words: Vec<String> = Vec::new();
    let mut i = 0;
    let mut pending: Option<Tok> = None; // More or Less, waiting for a size
    while i < parts.len() {
        match &parts[i] {
            Part::Tok(Tok::Kind(kind)) if plain.kind.is_none() => {
                plain.kind = Some(*kind);
                plain.understood.push(Understood::Kind(*kind));
            }
            Part::Tok(Tok::Period(period)) => {
                let (after, before) = period_range(*period, now);
                plain.after = after;
                plain.before = before;
                plain.understood.push(Understood::Period(*period));
            }
            Part::Tok(t @ (Tok::More | Tok::Less)) => pending = Some(*t),
            Part::Size(bytes) => {
                // "1 MB 以上": the comparison may follow the size.
                let after = match parts.get(i + 1) {
                    Some(Part::Tok(t @ (Tok::More | Tok::Less))) if pending.is_none() => {
                        i += 1;
                        Some(*t)
                    }
                    _ => None,
                };
                if pending.or(after) == Some(Tok::Less) {
                    plain.max_size = Some(*bytes);
                    plain.understood.push(Understood::AtMost(*bytes));
                } else {
                    plain.min_size = Some(*bytes);
                    plain.understood.push(Understood::AtLeast(*bytes));
                }
                pending = None;
            }
            Part::Tok(prep @ (Tok::In | Tok::Since)) => {
                let since = *prep == Tok::Since;
                let next = parts.get(i + 1);
                let date = match next {
                    Some(Part::Tok(Tok::MonthName(m))) => {
                        // "in March 2025" or the latest March.
                        let year = match parts.get(i + 2) {
                            Some(Part::Number(y)) if is_year(*y) => {
                                i += 1;
                                *y as i32
                            }
                            _ => latest_year_of(*m, now),
                        };
                        Some((year, *m))
                    }
                    Some(Part::MonthNum(m)) => Some((latest_year_of(*m, now), *m)),
                    Some(Part::Number(y)) if is_year(*y) => Some((*y as i32, 0)),
                    Some(Part::YearNum(y)) => Some((*y, 0)),
                    // "from last week": the period that follows says it.
                    _ => None,
                };
                match date {
                    Some((year, month)) => {
                        i += 1;
                        apply_date(&mut plain, year, month, since);
                    }
                    None => words.push(surface(&parts[i])),
                }
            }
            Part::YearNum(y) => {
                // "2024年3月" is March 2024.
                let month = match parts.get(i + 1) {
                    Some(Part::MonthNum(m)) => {
                        i += 1;
                        *m
                    }
                    _ => 0,
                };
                apply_date(&mut plain, *y, month, false);
            }
            Part::MonthNum(m) => apply_date(&mut plain, latest_year_of(*m, now), *m, false),
            other => words.push(surface(other)),
        }
        i += 1;
    }
    if plain.filters() {
        // Fillers and lone prepositions go once something was understood.
        plain.words = words
            .into_iter()
            .filter(|w| !w.is_empty() && !is_filler(w))
            .collect::<Vec<_>>()
            .join(" ");
    } else {
        plain.words = query.trim().to_string();
    }
    plain
}

fn is_year(n: i64) -> bool {
    (1970..=2200).contains(&n)
}

fn is_filler(word: &str) -> bool {
    let lower = word.to_lowercase();
    PHRASES
        .iter()
        .any(|(p, t)| *p == lower && matches!(t, Tok::Filler | Tok::In | Tok::Since))
}

fn surface(part: &Part) -> String {
    match part {
        Part::Word(w) => w.clone(),
        Part::Number(n) => n.to_string(),
        Part::Tok(t) => PHRASES
            .iter()
            .find(|(_, x)| x == t)
            .map(|(p, _)| p.to_string())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn apply_date(plain: &mut Plain, year: i32, month: u32, since: bool) {
    let start = local(year, month.max(1) as i32, 1);
    let end = if month == 0 || month == 12 {
        local(year + 1, 1, 1)
    } else {
        local(year, month as i32 + 1, 1)
    };
    plain.after = start;
    if since {
        plain.before = None;
        plain.understood.push(Understood::Since(year, month));
    } else {
        plain.before = end;
        plain.understood.push(if month == 0 {
            Understood::Year(year)
        } else {
            Understood::Month(year, month)
        });
    }
}

/// The year of the latest `month` up to now: in May, "March" is this
/// year's; in February it is last year's.
fn latest_year_of(month: u32, now: &glib::DateTime) -> i32 {
    if month as i32 <= now.month() {
        now.year()
    } else {
        now.year() - 1
    }
}

fn local(year: i32, month: i32, day: i32) -> Option<i64> {
    glib::DateTime::from_local(year, month, day, 0, 0, 0.0)
        .ok()
        .map(|t| t.to_unix())
}

fn period_range(period: Period, now: &glib::DateTime) -> (Option<i64>, Option<i64>) {
    let (y, m, d) = (now.year(), now.month(), now.day_of_month());
    let today = local(y, m, d);
    let day = 24 * 3600;
    match period {
        Period::Today => (today, None),
        Period::Yesterday => (
            glib::DateTime::from_local(y, m, d, 0, 0, 0.0)
                .and_then(|t| t.add_days(-1))
                .ok()
                .map(|t| t.to_unix()),
            today,
        ),
        Period::ThisWeek => (
            glib::DateTime::from_local(y, m, d, 0, 0, 0.0)
                .and_then(|t| t.add_days(1 - now.day_of_week()))
                .ok()
                .map(|t| t.to_unix()),
            None,
        ),
        Period::LastWeek => (Some(now.to_unix() - 7 * day), None),
        Period::ThisMonth => (local(y, m, 1), None),
        Period::LastMonth => {
            let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
            (local(py, pm, 1), local(y, m, 1))
        }
        Period::ThisYear => (local(y, 1, 1), None),
        Period::LastYear => (local(y - 1, 1, 1), local(y, 1, 1)),
    }
}

/// Splits a query into known phrases, sizes, numbers and plain words.
fn tokens(query: &str) -> Vec<Part> {
    let lower: Vec<char> = query.to_lowercase().chars().collect();
    let original: Vec<char> = query.chars().collect();
    // to_lowercase can change the length (rare: "İ"); then words keep the
    // lower-case form.
    let same = lower.len() == original.len();
    let mut phrases: Vec<(Vec<char>, Tok)> = PHRASES
        .iter()
        .map(|(p, t)| (p.chars().collect(), *t))
        .collect();
    phrases.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    let n = lower.len();
    let mut parts = Vec::new();
    let mut word = String::new();
    let flush = |word: &mut String, parts: &mut Vec<Part>| {
        if !word.is_empty() {
            parts.push(Part::Word(std::mem::take(word)));
        }
    };
    let mut i = 0;
    while i < n {
        let c = lower[i];
        let at_start = word.is_empty();
        if c.is_whitespace() || matches!(c, ',' | ';' | '!' | '?' | '、' | '。' | '，') {
            flush(&mut word, &mut parts);
            i += 1;
            continue;
        }
        if c.is_ascii_digit()
            && at_start
            && let Some((part, used)) = number_at(&lower, i)
        {
            parts.push(part);
            i += used;
            continue;
        }
        // Latin phrases only at a word start; CJK ones anywhere.
        if (at_start || !is_latin(c))
            && let Some((len, tok)) = phrase_at(&lower, i, &phrases)
        {
            flush(&mut word, &mut parts);
            parts.push(Part::Tok(tok));
            i += len;
            continue;
        }
        word.push(if same { original[i] } else { c });
        i += 1;
    }
    flush(&mut word, &mut parts);
    parts
}

fn is_latin(c: char) -> bool {
    c.is_alphanumeric() && (c as u32) < 0x2E80
}

fn phrase_at(text: &[char], i: usize, phrases: &[(Vec<char>, Tok)]) -> Option<(usize, Tok)> {
    phrases.iter().find_map(|(p, tok)| {
        let end = i + p.len();
        if end > text.len() || text[i..end] != p[..] {
            return None;
        }
        // A Latin phrase must end at a word boundary ("over" is not "overview").
        let last = p[p.len() - 1];
        if is_latin(last) && text.get(end).is_some_and(|c| is_latin(*c)) {
            return None;
        }
        Some((p.len(), *tok))
    })
}

/// A number at `i`: with a unit it is a size; with 年 or 月 a date part.
fn number_at(text: &[char], i: usize) -> Option<(Part, usize)> {
    let mut j = i;
    let mut digits = String::new();
    while j < text.len() && (text[j].is_ascii_digit() || matches!(text[j], '.' | ',')) {
        digits.push(if text[j] == ',' { '.' } else { text[j] });
        j += 1;
    }
    let digits = digits.trim_end_matches('.');
    let value: f64 = digits.parse().ok()?;
    let used_digits = i + digits.chars().count();
    let mut k = used_digits;
    while k < text.len() && text[k] == ' ' {
        k += 1;
    }
    for (unit, scale) in UNITS {
        let u: Vec<char> = unit.chars().collect();
        let end = k + u.len();
        if end <= text.len()
            && text[k..end] == u[..]
            && !text.get(end).is_some_and(|c| is_latin(*c))
        {
            return Some((Part::Size((value * *scale as f64).round() as u64), end - i));
        }
    }
    match text.get(used_digits) {
        Some('年') => Some((Part::YearNum(value as i32), used_digits + 1 - i)),
        Some('月') if (1.0..=12.0).contains(&value) => {
            Some((Part::MonthNum(value as u32), used_digits + 1 - i))
        }
        _ if digits.contains('.') => None,
        // Digits glued to letters ("mp3", "2024report") stay a word.
        Some(c) if is_latin(*c) => None,
        _ => Some((Part::Number(value as i64), used_digits - i)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wednesday 16 December 2026, 15:00 local.
    fn now() -> glib::DateTime {
        glib::DateTime::from_local(2026, 12, 16, 15, 0, 0.0).unwrap()
    }

    fn at(y: i32, m: i32, d: i32) -> Option<i64> {
        local(y, m, d)
    }

    #[test]
    fn the_example_from_the_plan() {
        let p = read("pdf from last week bigger than 1 MB", &now());
        assert_eq!(p.kind, Some(Kind::Pdfs));
        assert_eq!(p.after, Some(now().to_unix() - 7 * 24 * 3600));
        assert_eq!(p.before, None);
        assert_eq!(p.min_size, Some(1_000_000));
        assert_eq!(p.words, "");
        assert_eq!(
            p.understood,
            [
                Understood::Kind(Kind::Pdfs),
                Understood::Period(Period::LastWeek),
                Understood::AtLeast(1_000_000)
            ]
        );
    }

    #[test]
    fn every_language() {
        for q in [
            "pdf von letzte woche größer als 1 MB",
            "pdf de la semana pasada más de 1 MB",
            "pdf de la semaine dernière plus de 1 Mo",
            "先週のpdf 1MB以上",
            "上周的pdf 大于1MB",
        ] {
            let p = read(q, &now());
            assert_eq!(p.kind, Some(Kind::Pdfs), "{q}");
            assert_eq!(p.understood.len(), 3, "{q}: {:?}", p.understood);
            assert_eq!(p.min_size, Some(1_000_000), "{q}");
            assert!(p.after.is_some(), "{q}");
            assert_eq!(p.words, "", "{q}: {:?}", p.words);
        }
    }

    #[test]
    fn words_stay_and_nothing_understood_searches_as_typed() {
        let p = read("budget photos from yesterday", &now());
        assert_eq!(p.words, "budget");
        assert_eq!(p.kind, Some(Kind::Images));
        assert_eq!((p.after, p.before), (at(2026, 12, 15), at(2026, 12, 16)));
        let plain = read("the report of 2024", &now());
        assert!(!plain.filters());
        assert_eq!(plain.words, "the report of 2024");
        let overview = read("overview", &now());
        assert!(!overview.filters(), "“over” inside a word is not a size");
    }

    #[test]
    fn months_and_years_need_a_preposition() {
        let p = read("invoices in march", &now());
        assert_eq!((p.after, p.before), (at(2026, 3, 1), at(2026, 4, 1)));
        assert_eq!(p.words, "invoices");
        let p = read("march invoices", &now());
        assert!(!p.filters());
        let p = read("photos from 2024", &now());
        assert_eq!((p.after, p.before), (at(2024, 1, 1), at(2025, 1, 1)));
        let p = read("since may 2025", &now());
        assert_eq!((p.after, p.before), (at(2025, 5, 1), None));
        let p = read("2024年3月の写真", &now());
        assert_eq!((p.after, p.before), (at(2024, 3, 1), at(2024, 4, 1)));
        assert_eq!(p.kind, Some(Kind::Images));
    }

    #[test]
    fn periods() {
        let n = now();
        assert_eq!(period_range(Period::ThisWeek, &n), (at(2026, 12, 14), None));
        assert_eq!(
            period_range(Period::LastMonth, &n),
            (at(2026, 11, 1), at(2026, 12, 1))
        );
        assert_eq!(
            period_range(Period::LastYear, &n),
            (at(2025, 1, 1), at(2026, 1, 1))
        );
    }

    #[test]
    fn sizes() {
        assert_eq!(
            read("smaller than 2.5 GB", &now()).max_size,
            Some(2_500_000_000)
        );
        assert_eq!(read("videos 700MB", &now()).min_size, Some(700_000_000));
        assert_eq!(read("moins de 10 Ko", &now()).max_size, Some(10_000));
        assert_eq!(read("1MB未満", &now()).max_size, Some(1_000_000));
        // A bare number is part of the name.
        let p = read("mp3 128", &now());
        assert!(!p.filters());
    }

    #[test]
    fn accepts() {
        let p = read("pdf bigger than 1 MB", &now());
        assert!(p.accepts("pdfs", false, 2_000_000, 0));
        assert!(!p.accepts("pdfs", false, 10, 0));
        assert!(!p.accepts("images", false, 2_000_000, 0));
        assert!(!p.accepts("folders", true, 2_000_000, 0));
    }
}
