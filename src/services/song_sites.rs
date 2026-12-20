//! Thuthi: Online-Liedersuche auf tamilischen Liederseiten.
//!
//! Sucht auf tamilchristiansongs.in, christsquare.com und chordsver.com, lädt die
//! besten Treffer und bereitet den Text im Thuthi-Format auf: pro Strophe
//! Tamil-Zeilen, eine Trennzeile (U+200D) und die Umschrift darunter.
//! Die Seiten werden direkt vom PC aus abgerufen; es wird nichts gespeichert,
//! bevor der Nutzer „Übernehmen“ klickt.
use crate::services::lrclib::{urlencoding, LrcLibTrack};
use std::time::Duration;

/// Eine unterstützte Liederseite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    TamilChristianSongs,
    ChristSquare,
    ChordsVer,
}

pub const SITES: [Site; 3] = [Site::TamilChristianSongs, Site::ChristSquare, Site::ChordsVer];

impl Site {
    pub fn label(self) -> &'static str {
        match self {
            Site::TamilChristianSongs => "tamilchristiansongs.in",
            Site::ChristSquare => "christsquare.com",
            Site::ChordsVer => "chordsver.com",
        }
    }

    pub fn search_url(self, query: &str) -> String {
        let q = urlencoding(query.trim());
        match self {
            Site::TamilChristianSongs => format!("https://tamilchristiansongs.in/search/?q={q}"),
            Site::ChristSquare => {
                format!("https://www.christsquare.com/tamil-christian-songs/?songtitle={q}")
            }
            Site::ChordsVer => format!("https://www.chordsver.com/search?searchin=chords&s={q}"),
        }
    }

    /// Ist `url` eine Liedseite dieser Website?
    fn is_song_url(self, url: &str) -> bool {
        let path = url.split(['?', '#']).next().unwrap_or("");
        let segments: Vec<&str> = path
            .split('/')
            .skip(3)
            .filter(|s| !s.is_empty())
            .collect();
        match self {
            Site::TamilChristianSongs => {
                path.starts_with("https://tamilchristiansongs.in/lyrics/") && segments.len() == 2
            }
            Site::ChristSquare => {
                path.starts_with("https://www.christsquare.com/tamil-christian-songs/")
                    && segments.len() == 2
            }
            Site::ChordsVer => {
                (path.starts_with("https://www.chordsver.com/") || path.starts_with("https://chordsver.com/"))
                    && segments.len() == 2
                    && segments[1].ends_with("lyrics-chords")
            }
        }
    }
}

/// Ein Suchtreffer (noch ohne Liedtext).
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub site: Site,
    pub title: String,
    pub url: String,
}

/// Ein aufbereitetes Lied.
#[derive(Clone, Debug, PartialEq)]
pub struct SiteSong {
    pub title: String,
    pub artist: String,
    /// Fertiger Thuthi-Liedtext (Strophen durch Leerzeile getrennt).
    pub text: String,
    /// Wurde zu jeder Strophe eine Umschrift gefunden?
    pub has_transliteration: bool,
}

// ---------------------------------------------------------------- HTML → Text

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let Some(end) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "nbsp" => Some(' '),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            "hellip" => Some('…'),
            "rsquo" | "lsquo" => Some('\''),
            "rdquo" | "ldquo" => Some('"'),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => entity[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Entfernt einen Block wie `<script …>…</script>` komplett.
fn strip_element(html: &str, tag: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while let Some(start) = lower[pos..].find(&open).map(|i| i + pos) {
        // nur exakt dieser Tag („<head“ darf nicht „<header“ treffen)
        let next = lower.as_bytes().get(start + open.len()).copied().unwrap_or(b'>');
        if !(next == b'>' || next.is_ascii_whitespace() || next == b'/') {
            out.push_str(&html[pos..start + open.len()]);
            pos = start + open.len();
            continue;
        }
        out.push_str(&html[pos..start]);
        match lower[start..].find(&close) {
            Some(end) => pos = start + end + close.len(),
            None => {
                pos = html.len();
                break;
            }
        }
    }
    out.push_str(&html[pos.min(html.len())..]);
    out
}

/// HTML in Absätze (Listen von Zeilen) zerlegen.
pub fn html_to_paragraphs(html: &str) -> Vec<Vec<String>> {
    let mut html = html.to_string();
    for tag in ["script", "style", "head", "noscript", "svg", "button", "nav", "footer"] {
        html = strip_element(&html, tag);
    }
    // Tags durch Zeilenumbrüche ersetzen
    let mut text = String::with_capacity(html.len());
    let mut in_pre = 0usize;
    let mut chars = html.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '<' {
            if in_pre == 0 && (c == '\n' || c == '\r') {
                text.push(' ');
            } else {
                text.push(c);
            }
            continue;
        }
        let end = html[i..].find('>').map(|e| i + e).unwrap_or(html.len() - 1);
        let tag = html[i + 1..end].trim().to_ascii_lowercase();
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let closing = tag.starts_with('/');
        match name.as_str() {
            "br" => text.push('\n'),
            "pre" => {
                if closing {
                    in_pre = in_pre.saturating_sub(1);
                } else {
                    in_pre += 1;
                }
                text.push_str("\n\n");
            }
            "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "tr" | "section"
            | "article" | "header" | "ul" | "ol" | "table" => text.push_str("\n\n"),
            _ => {}
        }
        while chars.peek().is_some_and(|(j, _)| *j <= end) {
            chars.next();
        }
    }
    let text = decode_entities(&text);
    let mut paragraphs = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    paragraphs
}

// ---------------------------------------------------------------- Klassifizierung

fn is_tamil(c: char) -> bool {
    ('\u{0B80}'..='\u{0BFF}').contains(&c)
}

/// Anteil tamilischer Buchstaben an allen Buchstaben (0..1).
fn tamil_ratio(text: &str) -> f32 {
    let mut tamil = 0;
    let mut letters = 0;
    for c in text.chars() {
        if is_tamil(c) {
            tamil += 1;
            letters += 1;
        } else if c.is_alphabetic() {
            letters += 1;
        }
    }
    if letters == 0 { 0.0 } else { tamil as f32 / letters as f32 }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Tamil,
    Latin,
    Other,
}

fn is_chord_token(token: &str) -> bool {
    let t = token.trim_matches(|c| c == '(' || c == ')' || c == '|' || c == ',');
    if t.is_empty() {
        return true;
    }
    let mut chars = t.chars().peekable();
    if !matches!(chars.next(), Some('A'..='G')) {
        return false;
    }
    let rest: String = chars.collect();
    let rest = rest.trim_start_matches(['#', 'b']);
    let (main, bass) = rest.split_once('/').unwrap_or((rest, ""));
    let main_ok = main.is_empty()
        || ["m", "maj", "min", "sus", "dim", "aug", "add", "M"]
            .iter()
            .any(|p| main.starts_with(p) && main[p.len()..].chars().all(|c| c.is_ascii_digit()))
        || main.chars().all(|c| c.is_ascii_digit());
    let bass_ok = bass.is_empty() || (bass.starts_with(|c: char| ('A'..='G').contains(&c)) && bass.len() <= 2);
    main_ok && bass_ok
}

/// Akkordzeilen (nur Akkorde) und „KEY:“-Zeilen erkennen.
fn is_chord_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.to_ascii_uppercase().starts_with("KEY:") {
        return true;
    }
    !trimmed.is_empty() && trimmed.split_whitespace().all(is_chord_token)
}

fn classify(paragraph: &[String]) -> Kind {
    let joined = paragraph.join(" ");
    let ratio = tamil_ratio(&joined);
    let letters = joined.chars().filter(|c| c.is_alphabetic()).count();
    // Fließtext (z. B. versteckte „Kopieren“-Blöcke) ist kein Liedtext.
    if letters < 3 || paragraph.iter().any(|l| l.chars().count() > 120) {
        Kind::Other
    } else if ratio > 0.7 {
        Kind::Tamil
    } else if ratio < 0.02 {
        Kind::Latin
    } else {
        Kind::Other
    }
}

// ---------------------------------------------------------------- Lied aufbereiten

fn strip_number(line: &str) -> (String, bool) {
    let trimmed = line.trim_start();
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() && digits.len() <= 2 {
        let rest = &trimmed[digits.len()..];
        if let Some(rest) = rest.strip_prefix(['.', ')']) {
            return (rest.trim_start().to_string(), true);
        }
    }
    (line.to_string(), false)
}

/// Zusammenhängende Abschnitte gleicher Art (Tamil bzw. Umschrift) suchen.
fn runs(paragraphs: &[Vec<String>], kinds: &[Kind], want: Kind) -> Vec<std::ops::Range<usize>> {
    let mut result = Vec::new();
    let mut start = None;
    for (i, kind) in kinds.iter().enumerate() {
        if *kind == want {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            result.push(s..i);
        }
    }
    if let Some(s) = start {
        result.push(s..paragraphs.len());
    }
    result
}

fn line_count(paragraphs: &[Vec<String>], range: &std::ops::Range<usize>) -> usize {
    paragraphs[range.clone()].iter().map(Vec::len).sum()
}

/// Die Umschrift zur Tamil-Strophenfolge finden (gleiche Strophen- und Zeilenzahl).
fn find_transliteration(
    paragraphs: &[Vec<String>],
    latin_runs: &[std::ops::Range<usize>],
    tamil: &[Vec<String>],
) -> Option<Vec<Vec<String>>> {
    let counts: Vec<usize> = tamil.iter().map(Vec::len).collect();
    let total: usize = counts.iter().sum();
    // 1) exakt gleich aufgeteilte Absätze
    for run in latin_runs {
        let candidate = &paragraphs[run.clone()];
        for start in 0..candidate.len() {
            let slice = &candidate[start..];
            if slice.len() >= counts.len()
                && slice.iter().take(counts.len()).map(Vec::len).eq(counts.iter().copied())
            {
                return Some(slice[..counts.len()].to_vec());
            }
        }
    }
    // 2) gleiche Gesamtzeilenzahl → nach den Tamil-Strophen aufteilen
    for run in latin_runs {
        if line_count(paragraphs, run) == total {
            let lines: Vec<String> = paragraphs[run.clone()].iter().flatten().cloned().collect();
            let mut out = Vec::new();
            let mut pos = 0;
            for count in &counts {
                out.push(lines[pos..pos + count].to_vec());
                pos += count;
            }
            return Some(out);
        }
    }
    None
}

fn clean_title(raw: &str) -> String {
    let mut title = raw.trim().to_string();
    for suffix in [
        "Lyrics Song Chords PPT",
        "Lyrics & Chords",
        "Lyrics and Chords",
        "Lyrics",
        "Song Lyrics",
    ] {
        if let Some(pos) = title.find(suffix) {
            let before = title[..pos].trim_end().to_string();
            let after = title[pos + suffix.len()..].to_string();
            title = format!("{before}{after}");
        }
    }
    // „Latin - தமிழ்“ → Latin-Teil bevorzugen
    let parts: Vec<&str> = title
        .split([' ', '-', '–'])
        .filter(|w| !w.is_empty())
        .collect();
    let latin: Vec<&str> = parts.iter().copied().filter(|w| tamil_ratio(w) < 0.5).collect();
    let chosen = if latin.is_empty() { parts } else { latin };
    chosen
        .join(" ")
        .trim_matches(|c: char| c == '-' || c == '–' || c.is_whitespace())
        .to_string()
}

fn meta_content(html: &str, key: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let needle = format!("\"{key}\"");
    let mut pos = 0;
    while let Some(i) = lower[pos..].find(&needle).map(|i| i + pos) {
        let tag_start = lower[..i].rfind('<')?;
        let tag_end = lower[i..].find('>').map(|e| i + e)?;
        let tag = &html[tag_start..tag_end];
        if let Some(c) = tag.find("content=\"") {
            let rest = &tag[c + 9..];
            return rest.find('"').map(|e| decode_entities(&rest[..e]));
        }
        pos = tag_end;
    }
    None
}

fn first_h1(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<h1")?;
    let open_end = lower[start..].find('>')? + start + 1;
    let end = lower[open_end..].find("</h1>")? + open_end;
    let inner = &html[open_end..end];
    Some(html_to_paragraphs(inner).into_iter().flatten().collect::<Vec<_>>().join(" "))
}

fn find_artist(html: &str, site: Option<Site>) -> String {
    // „… song lyrics by Pr. X.“ (christsquare) oder „by X“ (chordsver)
    let paragraphs = html_to_paragraphs(html);
    let flat: Vec<String> = paragraphs.into_iter().flatten().collect();
    if site == Some(Site::ChordsVer) {
        if let Some(i) = flat.iter().position(|l| l == "by" || l.starts_with("by ")) {
            let line = &flat[i];
            let name = line.strip_prefix("by").unwrap_or("").trim();
            if !name.is_empty() {
                return name.to_string();
            }
            if let Some(next) = flat.get(i + 1) {
                return next.clone();
            }
        }
        if let Some(author) = meta_content(html, "article:author") {
            return author;
        }
    }
    if let Some(desc) = meta_content(html, "keywords").or_else(|| meta_content(html, "description")) {
        if let Some(pos) = desc.find("lyrics by ") {
            let rest = &desc[pos + 10..];
            // Satzende suchen, Abkürzungen wie „Pr.“, „Rev.“, „Dr.“ überspringen
            let end = rest
                .match_indices('.')
                .map(|(i, _)| i)
                .find(|&i| {
                    let word = rest[..i].rsplit(' ').next().unwrap_or("");
                    word.chars().count() > 3
                })
                .unwrap_or(rest.len());
            let name = rest[..end].trim();
            if !name.is_empty() && name.len() < 60 {
                return name.to_string();
            }
        }
    }
    String::new()
}

/// Thuthi: Tanglish-Zeilen – jedes Wort beginnt mit einem Großbuchstaben
/// („ummai aaradhanai seygirom“ → „Ummai Aaradhanai Seygirom“).
pub fn capitalize_words(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut at_word_start = true;
    for c in line.chars() {
        if c.is_alphabetic() {
            if at_word_start {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
            at_word_start = false;
        } else {
            out.push(c);
            // Apostroph gehört zum Wort (z. B. „Yesuvin'“)
            at_word_start = c != '\'' && c != '’';
        }
    }
    out
}

/// Liedseite → Thuthi-Lied. `None`, wenn kein Tamil-Liedtext gefunden wurde.
pub fn extract_song(html: &str, site: Option<Site>) -> Option<SiteSong> {
    let mut paragraphs: Vec<Vec<String>> = html_to_paragraphs(html)
        .into_iter()
        .map(|p| p.into_iter().filter(|l| !is_chord_line(l)).collect::<Vec<_>>())
        .filter(|p| !p.is_empty())
        .collect();
    // Ein Absatz, der Tamil- und Umschrift-Zeilen gemischt enthält, wird zeilenweise aufgeteilt.
    paragraphs = paragraphs
        .into_iter()
        .flat_map(|p| {
            let kinds: Vec<Kind> = p.iter().map(|l| classify(std::slice::from_ref(l))).collect();
            let mut out: Vec<Vec<String>> = Vec::new();
            let mut last = None;
            for (line, kind) in p.into_iter().zip(kinds) {
                if last != Some(kind) || out.is_empty() {
                    out.push(Vec::new());
                    last = Some(kind);
                }
                out.last_mut().unwrap().push(line);
            }
            out
        })
        .collect();
    let kinds: Vec<Kind> = paragraphs.iter().map(|p| classify(p)).collect();

    // Längster Tamil-Abschnitt = Liedtext
    let tamil_run = runs(&paragraphs, &kinds, Kind::Tamil)
        .into_iter()
        .max_by_key(|r| (line_count(&paragraphs, r), usize::MAX - r.start))?;
    if line_count(&paragraphs, &tamil_run) < 3 {
        return None;
    }
    let mut tamil: Vec<Vec<String>> = paragraphs[tamil_run.clone()].to_vec();
    let latin_runs: Vec<_> = runs(&paragraphs, &kinds, Kind::Latin);

    // Umschrift suchen; einzeilige Vorspann-Absätze (Untertitel) notfalls weglassen.
    let mut latin = None;
    for skip in 0..=2 {
        if skip > 0 && tamil.first().is_some_and(|p| p.len() <= 1) {
            tamil.remove(0);
        } else if skip > 0 {
            break;
        }
        latin = find_transliteration(&paragraphs, &latin_runs, &tamil);
        if latin.is_some() {
            break;
        }
    }
    if latin.is_none() {
        // Ohne Umschrift: einzeiligen Vorspann trotzdem entfernen
        while tamil.len() > 1 && tamil.first().is_some_and(|p| p.len() <= 1) {
            tamil.remove(0);
        }
    }

    let any_numbered = tamil.iter().any(|p| strip_number(&p[0]).1);
    let mut stanzas = Vec::new();
    for (i, tamil_stanza) in tamil.iter().enumerate() {
        let mut lines = Vec::new();
        let (first, numbered) = strip_number(&tamil_stanza[0]);
        if any_numbered {
            lines.push(if numbered { "#*Strophe".to_string() } else { "#*Refrain".to_string() });
        }
        lines.push(first);
        lines.extend(tamil_stanza[1..].iter().cloned());
        if let Some(latin) = latin.as_ref().and_then(|l| l.get(i)) {
            lines.push("\u{200D}".to_string());
            let (first, _) = strip_number(&latin[0]);
            lines.push(capitalize_words(&first));
            lines.extend(latin[1..].iter().map(|l| capitalize_words(l)));
        }
        stanzas.push(lines.join("\n"));
    }

    let title_source = first_h1(html)
        .or_else(|| meta_content(html, "og:title"))
        .unwrap_or_default();
    let mut title = clean_title(&title_source);
    if title.is_empty() {
        title = tamil[0][0].clone();
    }
    Some(SiteSong {
        title,
        artist: find_artist(html, site),
        text: stanzas.join("\n\n"),
        has_transliteration: latin.is_some(),
    })
}

// ---------------------------------------------------------------- Suche

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
}

/// Suchtreffer aus der Ergebnisseite lesen, nach Relevanz sortiert.
pub fn parse_search(site: Site, html: &str, query: &str) -> Vec<Hit> {
    let tokens: Vec<String> = normalize(query)
        .split_whitespace()
        .filter(|t| t.len() >= 2)
        .map(str::to_string)
        .collect();
    let mut hits: Vec<(usize, usize, Hit)> = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut pos = 0;
    while let Some(start) = lower[pos..].find("<a ").map(|i| i + pos) {
        let Some(tag_end) = lower[start..].find('>').map(|e| e + start) else { break };
        let tag = &html[start..tag_end];
        let close = lower[tag_end..].find("</a>").map(|e| e + tag_end).unwrap_or(tag_end);
        pos = close.max(tag_end + 1);
        let Some(href_pos) = tag.find("href=\"") else { continue };
        let href_rest = &tag[href_pos + 6..];
        let Some(href_end) = href_rest.find('"') else { continue };
        let mut url = decode_entities(&href_rest[..href_end]);
        if url.starts_with('/') {
            let base = match site {
                Site::TamilChristianSongs => "https://tamilchristiansongs.in",
                Site::ChristSquare => "https://www.christsquare.com",
                Site::ChordsVer => "https://www.chordsver.com",
            };
            url = format!("{base}{url}");
        }
        if !site.is_song_url(&url) {
            continue;
        }
        let url = url.split('#').next().unwrap_or(&url).to_string();
        let inner = &html[tag_end + 1..close];
        let paragraphs = html_to_paragraphs(inner);
        let title = paragraphs.first().map(|p| p.join(" ")).unwrap_or_default();
        let slug = url.trim_end_matches('/').rsplit('/').next().unwrap_or("").replace('-', " ");
        let haystack = normalize(&format!("{title} {slug}"));
        let score = tokens.iter().filter(|t| haystack.contains(t.as_str())).count();
        if score == 0 && !tokens.is_empty() {
            continue;
        }
        match hits.iter_mut().find(|(_, _, h)| h.url == url) {
            Some((_, _, existing)) => {
                if existing.title.is_empty() && !title.is_empty() {
                    existing.title = title;
                }
            }
            None => {
                let order = hits.len();
                hits.push((score, order, Hit { site, title, url }));
            }
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter()
        .map(|(_, _, mut hit)| {
            if hit.title.is_empty() {
                hit.title = clean_title(
                    &hit.url.trim_end_matches('/').rsplit('/').next().unwrap_or("").replace('-', " "),
                );
            }
            hit
        })
        .collect()
}

fn fetch(url: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into();
    let response = agent
        .get(url)
        .header(
            "User-Agent",
            concat!("Mozilla/5.0 (compatible; ThuthiPresenter/", env!("CARGO_PKG_VERSION"), ")"),
        )
        .header("Accept-Language", "ta,en;q=0.8")
        .call()
        .map_err(|e| e.to_string())?;
    response
        .into_body()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())
}

/// Treffer pro Seite, deren Liedtext vorab geladen wird.
const PAGES_PER_SITE: usize = 4;

fn track_from(site: Site, url: &str, song: SiteSong) -> LrcLibTrack {
    let id = url.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211));
    LrcLibTrack {
        id: (id >> 1) as i64,
        name: None,
        track_name: song.title,
        artist_name: song.artist,
        album_name: Some(if song.has_transliteration {
            site.label().to_string()
        } else {
            format!("{} · nur Tamil", site.label())
        }),
        duration: None,
        instrumental: false,
        plain_lyrics: None,
        synced_lyrics: None,
        prepared_text: Some(song.text),
    }
}

/// Welche bekannte Seite gehört zu diesem Link?
pub fn site_for_url(url: &str) -> Option<Site> {
    let host = url.split("://").nth(1)?.split('/').next()?.trim_start_matches("www.");
    SITES.into_iter().find(|site| site.label() == host)
}

/// Liedtext von einem beliebigen Link übernehmen (Tamil + Umschrift, falls vorhanden).
pub fn import_link(url: &str) -> Result<LrcLibTrack, String> {
    let page = fetch(url).map_err(|e| format!("Seite konnte nicht geladen werden: {e}"))?;
    let site = site_for_url(url);
    let song = extract_song(&page, site)
        .ok_or_else(|| "Auf dieser Seite wurde kein tamilischer Liedtext gefunden.".to_string())?;
    let mut track = track_from(site.unwrap_or(Site::TamilChristianSongs), url, song);
    if site.is_none() {
        let host = url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url);
        let tamil_only = track.album_name.as_deref().is_some_and(|a| a.contains("nur Tamil"));
        track.album_name = Some(if tamil_only { format!("{host} · nur Tamil") } else { host.to_string() });
    }
    Ok(track)
}

/// Sucht auf allen Liederseiten parallel und lädt die besten Treffer.
// ---------------------------------------------------------------- Schreibvarianten

/// Ähnlich klingende Tanglish-Schreibweisen (beide Richtungen werden probiert).
const SPELLING_RULES: &[(&str, &str)] = &[
    ("j", "y"),
    ("zh", "l"),
    ("zh", "z"),
    ("th", "t"),
    ("dh", "d"),
    ("ndh", "nth"),
    ("ae", "e"),
    ("ae", "ay"),
    ("oo", "u"),
    ("ee", "i"),
    ("w", "v"),
    ("sh", "s"),
    ("aa", "a"),
];

/// Vergleichsschlüssel: Schreibvarianten auf eine Form bringen (für die Sortierung).
pub fn spelling_key(word: &str) -> String {
    let mut w = word.to_lowercase();
    for (from, to) in [
        ("zh", "l"), ("z", "l"), ("j", "y"), ("th", "t"), ("dh", "d"), ("ae", "e"),
        ("ay", "e"), ("ee", "i"), ("oo", "u"), ("w", "v"), ("sh", "s"), ("kh", "k"),
        ("gh", "g"), ("bh", "b"), ("ph", "p"),
        // Tamil-Schrift unterscheidet stimmhaft/stimmlos nicht (த = th/dh, க = k/g, ப = p/b)
        ("d", "t"), ("g", "k"), ("b", "p"),
    ] {
        w = w.replace(from, to);
    }
    let mut out = String::new();
    for c in w.chars().filter(|c| c.is_alphanumeric()) {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out
}

/// Schreibvarianten eines Wortes (ohne das Wort selbst), wahrscheinlichste zuerst.
pub fn word_variants(word: &str) -> Vec<String> {
    let word = word.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    let mut push = |v: String, out: &mut Vec<String>| {
        if v != word && !v.is_empty() && !out.contains(&v) {
            out.push(v);
        }
    };
    for (a, b) in SPELLING_RULES {
        if word.contains(a) {
            push(word.replace(a, b), &mut out);
        }
        if word.contains(b) {
            push(word.replace(b, a), &mut out);
        }
    }
    // zwei Regeln kombiniert (z. B. „ujirodu ezhunthavare“ → „…ezhundhavarae“)
    let singles = out.clone();
    for first in singles.iter().take(6) {
        for (a, b) in SPELLING_RULES {
            if first.contains(a) {
                push(first.replace(a, b), &mut out);
            }
            if first.contains(b) {
                push(first.replace(b, a), &mut out);
            }
        }
    }
    out
}

/// Suchbegriffe für den zweiten Versuch: das längste Wort in seinen Varianten.
pub fn query_variants(query: &str) -> Vec<String> {
    let mut words: Vec<&str> = query.split_whitespace().filter(|w| w.chars().count() >= 4).collect();
    words.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    let mut out = Vec::new();
    for word in words.into_iter().take(2) {
        for variant in word_variants(word) {
            if !out.contains(&variant) {
                out.push(variant);
            }
        }
    }
    out
}

/// Wie gut passt ein Titel zur ursprünglichen Eingabe (0..1)?
pub fn similarity(query: &str, title: &str) -> f32 {
    let q: Vec<String> = query.split_whitespace().map(spelling_key).filter(|w| w.len() >= 2).collect();
    let t: Vec<String> = title.split_whitespace().map(spelling_key).collect();
    if q.is_empty() {
        return 0.0;
    }
    let hit = q
        .iter()
        .filter(|qw| t.iter().any(|tw| tw.starts_with(qw.as_str()) || qw.starts_with(tw.as_str()) || edit_distance(qw, tw) <= 1))
        .count();
    hit as f32 / q.len() as f32
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Höchstens so viele zusätzliche Anfragen pro Seite für Schreibvarianten.
const MAX_VARIANT_REQUESTS: usize = 8;

fn search_site(site: Site, query: &str) -> Vec<Hit> {
    fetch(&site.search_url(query))
        .map(|html| parse_search(site, &html, query))
        .unwrap_or_default()
}

/// Sucht auf allen Liederseiten parallel und lädt die besten Treffer.
/// Findet eine Seite nichts, werden typische Tanglish-Schreibvarianten probiert
/// (z. B. „ujirodu“ → „uyirodu“).
pub fn search_all(query: &str) -> Result<Vec<LrcLibTrack>, String> {
    let query = query.trim().to_string();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    // Thuthi: eingefügter Link → genau diese Seite laden und aufbereiten.
    if query.starts_with("http://") || query.starts_with("https://") {
        return import_link(&query).map(|track| vec![track]);
    }
    let handles: Vec<_> = SITES
        .iter()
        .map(|&site| {
            let query = query.clone();
            std::thread::spawn(move || -> Vec<LrcLibTrack> {
                let mut hits = search_site(site, &query);
                let mut used_variant = None;
                if hits.is_empty() {
                    for variant in query_variants(&query).into_iter().take(MAX_VARIANT_REQUESTS) {
                        hits = search_site(site, &variant);
                        if !hits.is_empty() {
                            used_variant = Some(variant);
                            break;
                        }
                    }
                }
                // Treffer, die der ursprünglichen Eingabe am ähnlichsten sind, zuerst
                if used_variant.is_some() {
                    hits.sort_by(|a, b| {
                        similarity(&query, &b.title)
                            .partial_cmp(&similarity(&query, &a.title))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
                let hits: Vec<Hit> = hits.into_iter().take(PAGES_PER_SITE).collect();
                let pages: Vec<_> = hits
                    .into_iter()
                    .map(|hit| {
                        let variant = used_variant.clone();
                        std::thread::spawn(move || {
                            fetch(&hit.url)
                                .ok()
                                .and_then(|page| extract_song(&page, Some(site)))
                                .map(|song| {
                                    let mut track = track_from(site, &hit.url, song);
                                    if let (Some(v), Some(album)) = (variant, track.album_name.as_mut()) {
                                        album.push_str(&format!(" · gesucht als „{v}“"));
                                    }
                                    track
                                })
                        })
                    })
                    .collect();
                pages.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
            })
        })
        .collect();
    let mut tracks: Vec<LrcLibTrack> = handles.into_iter().filter_map(|h| h.join().ok()).flatten().collect();
    // Mit Umschrift zuerst, dann nach Ähnlichkeit zur Eingabe
    tracks.sort_by(|a, b| {
        let tamil_only = |t: &LrcLibTrack| t.album_name.as_deref().is_some_and(|a| a.contains("nur Tamil"));
        tamil_only(a).cmp(&tamil_only(b)).then(
            similarity(&query, b.title())
                .partial_cmp(&similarity(&query, a.title()))
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    // Doppelte Lieder (gleicher Text) entfernen
    let mut seen = std::collections::HashSet::new();
    tracks.retain(|t| seen.insert(t.prepared_text.clone()));
    if tracks.is_empty() {
        // Englische Lieder: weiterhin LRCLIB
        return crate::services::lrclib::search_lyrics(&query, None);
    }
    Ok(tracks)
}

#[cfg(test)]
#[path = "song_sites_tests.rs"]
mod tests;
