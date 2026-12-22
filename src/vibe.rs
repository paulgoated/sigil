//! Recommendations like the original Riff's `/api/vibe`: for a few seed songs, gather
//! the YouTube Music radio of each seed plus Deezer's related artists and artist radio,
//! score every candidate by its source and the seed's weight, and pick the best ones,
//! at most two per artist and none the listener already knows.
//! Used by the Daily Mixes and by Autoplay.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::library::{Remote, RemoteMeta, Source};
use crate::net;
use crate::online::{self, Hit};

/// A song the recommendations start from.
#[derive(Clone)]
pub struct Seed {
    pub artist: String,
    pub title: String,
    /// YouTube video id when the song is a YouTube one; otherwise it is looked up.
    pub video_id: Option<String>,
    pub weight: f32,
}

/// Artist name for comparing: no "official"/"vevo"/"topic", lower case, plain words.
pub fn norm_artist(name: &str) -> String {
    let mut s = String::new();
    for word in name.split(|c: char| !(c.is_alphanumeric() || c == '&' || c == '-' || c == '_')) {
        let w = word.to_lowercase();
        if w.is_empty() || ["official", "vevo", "records", "topic"].contains(&w.as_str()) {
            continue;
        }
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&w);
    }
    s
}

/// "artist::title" key that treats remixes, live takes and "feat." versions as the same song.
pub fn track_key(artist: &str, title: &str) -> String {
    let first = crate::app::main_artist(&artist.replace(" - Topic", ""));
    format!("{}::{}", plain(&norm_artist(&first)), title_root(title))
}

fn plain(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' }).collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Title without brackets, "feat." parts and version words.
fn title_root(title: &str) -> String {
    let mut t = String::new();
    let mut depth = 0;
    for c in title.to_lowercase().chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => t.push(c),
            _ => {}
        }
    }
    for sep in [" feat", " ft.", " ft "] {
        if let Some(i) = t.find(sep) {
            t.truncate(i);
        }
    }
    const DROP: [&str; 14] = ["slowed", "reverb", "sped", "nightcore", "remix", "edit", "version", "prod", "official", "audio", "video", "lyrics", "lyric", "remastered"];
    plain(&t).split(' ').filter(|w| !DROP.contains(w)).collect::<Vec<_>>().join(" ")
}

/// Small random numbers without a dependency (xorshift64).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    pub fn from_time() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        Self::new(t)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number in 0..1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for k in (1..v.len()).rev() {
            let j = (self.next() % (k as u64 + 1)) as usize;
            v.swap(k, j);
        }
    }
}

/// Up to `n` seeds, heavier ones more likely (the original's `pickWeightedSeeds`).
fn pick_seeds(seeds: &[Seed], n: usize, rng: &mut Rng) -> Vec<Seed> {
    let mut pool: Vec<Seed> = seeds.to_vec();
    let mut out = Vec::new();
    while !pool.is_empty() && out.len() < n {
        let total: f32 = pool.iter().map(|s| s.weight.max(0.05)).sum();
        let mut at = rng.unit() * total;
        let mut idx = pool.len() - 1;
        for (i, s) in pool.iter().enumerate() {
            at -= s.weight.max(0.05);
            if at <= 0.0 {
                idx = i;
                break;
            }
        }
        out.push(pool.remove(idx));
    }
    out
}

struct Candidate {
    hit: Hit,
    score: f32,
    /// A YouTube hit plays straight away; a Deezer one is looked up on YouTube first.
    direct: bool,
}

/// Recommended songs for `seeds`, best first. `avoid` holds `track_key`s that must not appear.
pub fn recommend(seeds: &[Seed], avoid: &HashSet<String>, limit: usize, rng: &mut Rng) -> Vec<Hit> {
    let chosen = pick_seeds(seeds, 4, rng);
    let salts: Vec<u64> = chosen.iter().map(|_| rng.next()).collect();
    // Each seed's sources are fetched in parallel, like the original's Promise.all.
    let lists: Vec<Vec<(Hit, f32, bool)>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = chosen.iter().zip(salts).map(|(seed, salt)| scope.spawn(move || gather(seed, salt))).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
    });

    let mut seed_keys: HashSet<String> = chosen.iter().map(|s| track_key(&s.artist, &s.title)).collect();
    seed_keys.extend(avoid.iter().cloned());
    let mut grouped: HashMap<String, Candidate> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for (hit, score, direct) in lists.into_iter().flatten() {
        let key = track_key(&hit.meta.artist, &hit.meta.title);
        if key.ends_with("::") || seed_keys.contains(&key) {
            continue;
        }
        match grouped.get_mut(&key) {
            Some(c) => {
                c.score += score;
                if direct && !c.direct {
                    c.hit = hit;
                    c.direct = true;
                }
            }
            None => {
                order.push(key.clone());
                grouped.insert(key, Candidate { hit, score, direct });
            }
        }
    }
    let mut ranked: Vec<Candidate> = order.into_iter().filter_map(|k| grouped.remove(&k)).collect();
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));

    let mut per_artist: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    for c in ranked {
        if out.len() >= limit {
            break;
        }
        let artist = norm_artist(&crate::app::main_artist(&c.hit.meta.artist));
        let n = per_artist.entry(artist).or_insert(0);
        if *n >= 2 {
            continue;
        }
        *n += 1;
        out.push(c.hit);
    }
    out
}

/// All candidates for one seed with their scores (the original's `gatherCandidates` and `rankCandidates`).
fn gather(seed: &Seed, salt: u64) -> Vec<(Hit, f32, bool)> {
    let w = seed.weight.max(0.05);
    let mut rng = Rng::new(salt);
    let mut out = Vec::new();
    let (radio, deezer) = std::thread::scope(|scope| {
        let radio = scope.spawn(|| ytm_radio(seed).unwrap_or_default());
        let deezer = scope.spawn(|| deezer_sources(&seed.artist, &mut rng));
        (radio.join().unwrap_or_default(), deezer.join().unwrap_or_default())
    });
    for hit in radio {
        out.push((hit, (8.0 + 0.7 * 1.3) * w, true));
    }
    for (hit, base) in deezer {
        out.push((hit, base * w, false));
    }
    out
}

/// YouTube Music's radio for the seed ("RDAMVM" + video id), the source the original trusts most.
fn ytm_radio(seed: &Seed) -> Result<Vec<Hit>, String> {
    let vid = match &seed.video_id {
        Some(v) => v.clone(),
        None => {
            let q = format!("{} - {}", seed.artist, seed.title);
            let first = online::ytm_search(&q)?.into_iter().next().ok_or("no match")?;
            first.key.to_string_lossy().trim_start_matches("yt:").to_string()
        }
    };
    let body = serde_json::json!({
        "context": {"client": {"clientName": "WEB_REMIX", "clientVersion": online::YTM_VERSION, "hl": "en", "gl": "US"}},
        "videoId": vid,
        "playlistId": format!("RDAMVM{vid}"),
        "isAudioOnly": true,
    });
    let json = net::post_json(
        "https://music.youtube.com/youtubei/v1/next?prettyPrint=false",
        &[("Origin", "https://music.youtube.com"), ("Referer", "https://music.youtube.com/")],
        &body,
    )?;
    let items = json
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/contents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for wrap in &items {
        let p = wrap
            .get("playlistPanelVideoRenderer")
            .or_else(|| wrap.pointer("/playlistPanelVideoWrapperRenderer/primaryRenderer/playlistPanelVideoRenderer"));
        let Some(p) = p else { continue };
        let Some(id) = p["videoId"].as_str() else { continue };
        if id == vid {
            continue;
        }
        let text = |v: &Value| v.pointer("/runs/0/text").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let title = text(&p["title"]);
        let artist = text(&p["longBylineText"]).replace(" - Topic", "");
        if title.is_empty() {
            continue;
        }
        let duration = online::parse_clock(&text(&p["lengthText"]));
        if duration.is_some_and(|d| d < 60.0 || d > 900.0) {
            continue;
        }
        let thumb = p
            .pointer("/thumbnail/thumbnails")
            .and_then(Value::as_array)
            .and_then(|t| t.last())
            .and_then(|t| t["url"].as_str())
            .map(online::big_google_thumb);
        out.push(online::Hit::new(
            id,
            RemoteMeta {
                title,
                artist,
                album: String::new(),
                duration,
                remote: Remote { source: Source::YouTube, url: format!("https://music.youtube.com/watch?v={id}"), thumb },
            },
        ));
    }
    Ok(out)
}

/// Deezer's related artists' top songs (score 6 + match) and the artist's radio (score 4.7).
fn deezer_sources(artist: &str, rng: &mut Rng) -> Vec<(Hit, f32)> {
    let Some(id) = deezer_artist_id(artist) else { return Vec::new() };
    let mut out = Vec::new();

    if let Ok(rel) = net::get_json(&format!("https://api.deezer.com/artist/{id}/related?limit=25")) {
        let mut related = rel["data"].as_array().cloned().unwrap_or_default();
        rng.shuffle(&mut related);
        related.truncate(6);
        let tops: Vec<Vec<Value>> = std::thread::scope(|scope| {
            let jobs: Vec<_> = related
                .iter()
                .map(|a| {
                    let aid = a["id"].as_u64().unwrap_or(0);
                    scope.spawn(move || {
                        net::get_json(&format!("https://api.deezer.com/artist/{aid}/top?limit=15"))
                            .ok()
                            .and_then(|v| v["data"].as_array().cloned())
                            .unwrap_or_default()
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
        });
        for (rank, mut list) in tops.into_iter().enumerate() {
            rng.shuffle(&mut list);
            let matched = 1.0 - (rank as f32 / 12.0) * 0.6;
            out.extend(list.iter().take(4).filter_map(deezer_hit).map(|h| (h, 6.0 + matched)));
        }
    }

    if let Ok(radio) = net::get_json(&format!("https://api.deezer.com/artist/{id}/radio?limit=40")) {
        let mut list = radio["data"].as_array().cloned().unwrap_or_default();
        rng.shuffle(&mut list);
        out.extend(list.iter().take(25).filter_map(deezer_hit).map(|h| (h, 4.0 + 0.7)));
    }
    out
}

fn deezer_artist_id(artist: &str) -> Option<u64> {
    let name = crate::app::main_artist(artist);
    if name.is_empty() {
        return None;
    }
    let found = net::get_json(&format!("https://api.deezer.com/search/artist?q={}&limit=1", net::encode(&name))).ok()?;
    found.pointer("/data/0/id")?.as_u64()
}

fn deezer_hit(t: &Value) -> Option<Hit> {
    let title = t["title"].as_str()?;
    let duration = t["duration"].as_f64().map(|d| d as f32);
    if duration.is_some_and(|d| d < 60.0 || d > 900.0) {
        return None;
    }
    let thumb = t["album"]["cover_xl"].as_str().or(t["album"]["cover_big"].as_str()).map(str::to_owned);
    Some(online::by_name(
        format!("dz:{}", t["id"].as_u64()?),
        title.to_string(),
        t["artist"]["name"].as_str().unwrap_or("").to_string(),
        t["album"]["title"].as_str().unwrap_or("").to_string(),
        duration,
        thumb,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_versions_and_features() {
        assert_eq!(track_key("Crawla", "Evil Boy (Slowed + Reverb)"), track_key("Crawla - Topic", "Evil Boy"));
        assert_eq!(track_key("A & B", "Song feat. C"), track_key("A", "Song"));
        assert_ne!(track_key("A", "Song"), track_key("A", "Other"));
    }

    #[test]
    #[ignore]
    fn net_recommend() {
        let seeds = [Seed { artist: "Crawla".into(), title: "Evil Boy".into(), video_id: None, weight: 3.0 }];
        let hits = recommend(&seeds, &HashSet::new(), 16, &mut Rng::new(42));
        for h in &hits {
            println!("{} - {}", h.meta.artist, h.meta.title);
        }
        assert!(hits.len() >= 8, "only {} songs", hits.len());
        let crawla = hits.iter().filter(|h| norm_artist(&h.meta.artist) == "crawla").count();
        assert!(crawla <= 2);
    }
}
