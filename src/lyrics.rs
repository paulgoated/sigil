//! Lyrics from LRCLIB (time-synced when available), like Riff.

use serde_json::Value;

use crate::net;

#[derive(Clone, Default)]
pub struct Lyrics {
    /// (start seconds, line). Empty when only plain lyrics exist.
    pub synced: Vec<(f32, String)>,
    pub plain: Vec<String>,
    pub instrumental: bool,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.synced.is_empty() && self.plain.is_empty() && !self.instrumental
    }

    /// Index of the line being sung at `t` seconds.
    pub fn line_at(&self, t: f32) -> Option<usize> {
        let i = self.synced.partition_point(|(s, _)| *s <= t + 0.15);
        i.checked_sub(1)
    }
}

/// Strips "(Official Video)", "[Lyrics]", "- Topic" and similar from titles.
pub fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    let mut group = String::new();
    for c in s.chars() {
        match c {
            '(' | '[' => {
                depth += 1;
                group.clear();
                group.push(c);
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                group.push(c);
                let g = group.to_lowercase();
                let noise = ["official", "lyric", "audio", "video", "visualizer", "hd", "hq", "4k", "remaster", "explicit", "mv", "clip"];
                if !noise.iter().any(|n| g.contains(n)) {
                    out.push_str(&group);
                }
                group.clear();
            }
            _ if depth > 0 => group.push(c),
            _ => out.push(c),
        }
    }
    out.replace(" - Topic", "").split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn fetch(artist: &str, title: &str, duration: Option<f32>) -> Result<Lyrics, String> {
    let (artist, title) = (clean(artist), clean(title));
    // YouTube titles are often "Artist - Song".
    let (artist, title) = match title.split_once(" - ") {
        Some((a, t)) if artist.is_empty() || a.to_lowercase().contains(&artist.to_lowercase()) => (a.to_string(), t.to_string()),
        _ => (artist, title),
    };
    let mut url = format!("https://lrclib.net/api/get?artist_name={}&track_name={}", net::encode(&artist), net::encode(&title));
    if let Some(d) = duration {
        url.push_str(&format!("&duration={}", d.round() as u32));
    }
    if let Ok(v) = net::get_json(&url) {
        if let Some(l) = parse(&v) {
            return Ok(l);
        }
    }
    let q = net::encode(format!("{artist} {title}").trim());
    let list = net::get_json(&format!("https://lrclib.net/api/search?q={q}"))?;
    let items = list.as_array().cloned().unwrap_or_default();
    // Prefer synced lyrics with the closest duration.
    let best = items
        .iter()
        .filter(|v| v["syncedLyrics"].is_string() || v["plainLyrics"].is_string())
        .min_by_key(|v| {
            let synced = if v["syncedLyrics"].is_string() { 0 } else { 100_000 };
            let diff = match (duration, v["duration"].as_f64()) {
                (Some(d), Some(x)) => ((d as f64 - x).abs() * 10.0) as i64,
                _ => 5_000,
            };
            synced + diff
        });
    best.and_then(parse).ok_or_else(|| "No lyrics found for this song.".to_string())
}

fn parse(v: &Value) -> Option<Lyrics> {
    let mut l = Lyrics { instrumental: v["instrumental"].as_bool().unwrap_or(false), ..Default::default() };
    if let Some(s) = v["syncedLyrics"].as_str() {
        l.synced = parse_lrc(s);
    }
    if let Some(p) = v["plainLyrics"].as_str() {
        l.plain = p.lines().map(|x| x.trim().to_string()).collect();
    }
    (!l.is_empty()).then_some(l)
}

/// "[01:23.45] text" lines; one line may carry several time tags.
pub fn parse_lrc(text: &str) -> Vec<(f32, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            let tag = &stripped[..end];
            if let Some((m, s)) = tag.split_once(':') {
                if let (Ok(m), Ok(s)) = (m.parse::<f32>(), s.parse::<f32>()) {
                    times.push(m * 60.0 + s);
                }
            }
            rest = &stripped[end + 1..];
        }
        for t in times {
            out.push((t, rest.trim().to_string()));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Languages offered for lyric translation: (code, name).
pub const LANGS: [(&str, &str); 8] = [
    ("id", "Indonesia"),
    ("en", "English"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("es", "Español"),
    ("pt", "Português"),
    ("fr", "Français"),
    ("de", "Deutsch"),
];

/// Translates lines with Google Translate; the result has one entry per input line.
pub fn translate(lines: &[String], target: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    // Send in chunks so the URL stays short.
    let mut start = 0;
    while start < lines.len() {
        let mut end = start;
        let mut len = 0;
        while end < lines.len() && (end == start || len + lines[end].len() < 1200) {
            len += lines[end].len() + 1;
            end += 1;
        }
        let chunk = &lines[start..end];
        let q = chunk.join("\n");
        let url = format!(
            "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={target}&dt=t&q={}",
            crate::net::encode(&q)
        );
        let v = crate::net::get_json(&url)?;
        let text: String = v[0].as_array().ok_or("No translation")?.iter().filter_map(|s| s[0].as_str()).collect();
        let mut got: Vec<String> = text.split('\n').map(|s| s.trim().to_string()).collect();
        got.resize(chunk.len(), String::new());
        // A line that comes back unchanged (names, "oh oh") is left out.
        for (src, tr) in chunk.iter().zip(got) {
            out.push(if tr.eq_ignore_ascii_case(src.trim()) { String::new() } else { tr });
        }
        start = end;
    }
    Ok(out)
}
