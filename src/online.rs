//! Online catalog: YouTube Music and SoundCloud search, playlist import.

use std::path::PathBuf;

use serde_json::Value;

use crate::library::{Remote, RemoteMeta, Source};
use crate::net;

/// A song found online, with its library key.
#[derive(Clone)]
pub struct Hit {
    pub key: PathBuf,
    pub meta: RemoteMeta,
}

impl Hit {
    pub fn new(id: &str, meta: RemoteMeta) -> Self {
        Self { key: meta.key(id), meta }
    }
}

pub const YTM_VERSION: &str = "1.20250101.01.00";
/// Search filter "Songs" (same params the original app sends).
const YTM_SONGS: &str = "EgWKAQIIAWoMEA4QChADEAQQCRAF";

pub fn search(source: Source, query: &str) -> Result<Vec<Hit>, String> {
    match source {
        Source::YouTube => ytm_search(query),
        Source::SoundCloud => sc_search(query),
    }
}

/// YouTube Music "Songs" search through the web client's API.
pub fn ytm_search(query: &str) -> Result<Vec<Hit>, String> {
    let body = serde_json::json!({
        "context": {"client": {"clientName": "WEB_REMIX", "clientVersion": YTM_VERSION, "hl": "en", "gl": "US"}},
        "query": query,
        "params": YTM_SONGS,
    });
    let json = net::post_json(
        "https://music.youtube.com/youtubei/v1/search?prettyPrint=false",
        &[("Origin", "https://music.youtube.com"), ("Referer", "https://music.youtube.com/")],
        &body,
    )?;
    let mut items = Vec::new();
    collect_items(&json, &mut items);
    Ok(items.into_iter().filter_map(parse_ytm_item).collect())
}

fn collect_items<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(item) = map.get("musicResponsiveListItemRenderer") {
                out.push(item);
                return;
            }
            map.values().for_each(|c| collect_items(c, out));
        }
        Value::Array(list) => list.iter().for_each(|c| collect_items(c, out)),
        _ => {}
    }
}

fn runs(col: &Value) -> Vec<String> {
    col.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
        .and_then(Value::as_array)
        .map(|r| r.iter().filter_map(|x| x["text"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

fn parse_ytm_item(item: &Value) -> Option<Hit> {
    let id = item
        .pointer("/playlistItemData/videoId")
        .or_else(|| item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId"))?
        .as_str()?;
    let cols = item["flexColumns"].as_array()?;
    let title = runs(cols.first()?).concat();
    // Second column: "Artist • Album • 3:21" (the album part is missing for singles sometimes).
    let info = cols.get(1).map(runs).unwrap_or_default().concat();
    let parts: Vec<&str> = info.split(" \u{2022} ").map(str::trim).collect();
    let duration = parts.last().and_then(|d| parse_clock(d));
    let artist = parts.first().copied().unwrap_or("").to_string();
    let album = if parts.len() >= 3 { parts[parts.len() - 2].to_string() } else { String::new() };
    let thumb = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|t| t.last())
        .and_then(|t| t["url"].as_str())
        .map(big_google_thumb);
    Some(Hit::new(
        id,
        RemoteMeta {
            title,
            artist,
            album,
            duration,
            remote: Remote { source: Source::YouTube, url: format!("https://music.youtube.com/watch?v={id}"), thumb },
        },
    ))
}

/// "3:21" or "1:02:03" to seconds.
pub fn parse_clock(s: &str) -> Option<f32> {
    let mut total = 0.0;
    let mut any = false;
    for part in s.split(':') {
        total = total * 60.0 + part.trim().parse::<f32>().ok()?;
        any = true;
    }
    any.then_some(total)
}

/// Google image URLs carry their size after `=`; ask for a big square.
pub fn big_google_thumb(url: &str) -> String {
    if url.contains("googleusercontent.com") {
        if let Some(i) = url.rfind('=') {
            return format!("{}=w544-h544-l90-rj", &url[..i]);
        }
    }
    url.to_string()
}

pub fn sc_search(query: &str) -> Result<Vec<Hit>, String> {
    let q = format!("scsearch15:{query}");
    let json = net::yt_dlp_json(&["-J", "--flat-playlist", &q])?;
    Ok(json["entries"].as_array().map(|e| e.iter().filter_map(sc_entry).collect()).unwrap_or_default())
}

fn sc_entry(e: &Value) -> Option<Hit> {
    let id = e["id"].as_str()?;
    let url = e["webpage_url"].as_str().or(e["url"].as_str())?.to_string();
    let thumb = e["thumbnails"]
        .as_array()
        .and_then(|t| t.last())
        .and_then(|t| t["url"].as_str())
        .map(|u| u.replace("-original.", "-t500x500."));
    Some(Hit::new(
        id,
        RemoteMeta {
            title: e["title"].as_str().unwrap_or("").to_string(),
            artist: e["uploader"].as_str().unwrap_or("").to_string(),
            album: String::new(),
            duration: e["duration"].as_f64().map(|d| d as f32),
            remote: Remote { source: Source::SoundCloud, url, thumb },
        },
    ))
}

// ------------------------------------------------------------------ import

pub struct Imported {
    pub name: String,
    pub hits: Vec<Hit>,
}

/// Imports a playlist or album link: YouTube / YouTube Music, SoundCloud, Spotify, Deezer or Apple Music.
pub fn import(url: &str) -> Result<Imported, String> {
    let url = url.trim();
    if url.contains("open.spotify.com/") {
        return import_spotify(url);
    }
    if url.contains("deezer.com/") || url.contains("deezer.page.link/") {
        return import_deezer(url);
    }
    if url.contains("music.apple.com/") {
        return import_apple(url);
    }
    let json = net::yt_dlp_json(&["-J", "--flat-playlist", "--yes-playlist", url])?;
    let name = json["title"].as_str().unwrap_or("Imported playlist").to_string();
    let extractor = json["extractor_key"].as_str().unwrap_or("").to_lowercase();
    let entries = json["entries"].as_array().ok_or("That link is not a playlist or album.")?;
    let hits: Vec<Hit> = entries
        .iter()
        .filter_map(|e| if extractor.contains("soundcloud") { sc_entry(e) } else { yt_entry(e) })
        .collect();
    if hits.is_empty() {
        return Err("The playlist is empty or private.".into());
    }
    Ok(Imported { name, hits })
}

fn yt_entry(e: &Value) -> Option<Hit> {
    let id = e["id"].as_str()?;
    let artist = e["channel"]
        .as_str()
        .or(e["uploader"].as_str())
        .unwrap_or("")
        .trim_end_matches(" - Topic")
        .to_string();
    Some(Hit::new(
        id,
        RemoteMeta {
            title: e["title"].as_str().unwrap_or("").to_string(),
            artist,
            album: String::new(),
            duration: e["duration"].as_f64().map(|d| d as f32),
            remote: Remote {
                source: Source::YouTube,
                url: format!("https://music.youtube.com/watch?v={id}"),
                thumb: Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")),
            },
        },
    ))
}

/// Spotify has no audio here: songs are matched on YouTube Music by name when played.
fn import_spotify(url: &str) -> Result<Imported, String> {
    let path = url.split("open.spotify.com/").nth(1).unwrap_or("");
    let path = path.split('?').next().unwrap_or("");
    let path = path.strip_prefix("intl-").map(|p| p.split_once('/').map_or(p, |x| x.1)).unwrap_or(path);
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let (kind, id) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if !matches!(kind, "playlist" | "album") || id.is_empty() {
        return Err("Use a Spotify playlist or album link.".into());
    }
    let html = net::get_text(&format!("https://open.spotify.com/embed/{kind}/{id}"))?;
    let start = html.find("<script id=\"__NEXT_DATA__\"").ok_or("Spotify page changed; cannot read it.")?;
    let body = &html[start..];
    let body = &body[body.find('>').ok_or("Spotify page changed")? + 1..];
    let body = &body[..body.find("</script>").ok_or("Spotify page changed")?];
    let json: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let entity = json.pointer("/props/pageProps/state/data/entity").ok_or("Spotify page changed; cannot read it.")?;
    let name = entity["name"].as_str().or(entity["title"].as_str()).unwrap_or("Spotify playlist").to_string();
    let cover = entity
        .pointer("/coverArt/sources")
        .and_then(Value::as_array)
        .and_then(|s| s.first())
        .and_then(|s| s["url"].as_str())
        .map(str::to_owned);
    let list = entity["trackList"].as_array().ok_or("No tracks found.")?;
    let hits = list
        .iter()
        .filter_map(|t| {
            let title = t["title"].as_str()?.to_string();
            let artist = t["subtitle"].as_str().unwrap_or("").replace('\u{a0}', " ");
            let uid = t["uri"].as_str().unwrap_or(&title).rsplit(':').next().unwrap_or("").to_string();
            let meta = RemoteMeta {
                title: title.clone(),
                artist: artist.clone(),
                album: if kind == "album" { name.clone() } else { String::new() },
                duration: t["duration"].as_f64().map(|ms| (ms / 1000.0) as f32),
                remote: Remote {
                    source: Source::YouTube,
                    url: format!("search:{artist} {title}"),
                    thumb: cover.clone(),
                },
            };
            Some(Hit { key: PathBuf::from(format!("sp:{uid}")), meta })
        })
        .collect();
    Ok(Imported { name, hits })
}

/// A song found by name elsewhere, played from YouTube Music.
pub fn by_name(key: String, title: String, artist: String, album: String, duration: Option<f32>, thumb: Option<String>) -> Hit {
    let meta = RemoteMeta {
        remote: Remote { source: Source::YouTube, url: format!("search:{artist} {title}"), thumb },
        title,
        artist,
        album,
        duration,
    };
    Hit { key: PathBuf::from(key), meta }
}

/// Deezer playlists and albums, through Deezer's public API.
fn import_deezer(url: &str) -> Result<Imported, String> {
    let mut url = url.to_string();
    // Short share links redirect to a page that names the real one.
    if !url.contains("www.deezer.com/") && !url.contains("//deezer.com/") {
        let html = net::get_text(&url)?;
        let at = html.find("deezer.com/").ok_or("Cannot open that Deezer link.")?;
        url = format!("https://www.{}", &html[at..at + 80.min(html.len() - at)]);
    }
    let path = url.split("deezer.com/").nth(1).unwrap_or("");
    let parts: Vec<&str> = path.split(['/', '?', '"', '&']).filter(|p| !p.is_empty()).collect();
    let (kind, id) = match parts.iter().position(|p| *p == "playlist" || *p == "album") {
        Some(i) => (parts[i], parts.get(i + 1).copied().unwrap_or("")),
        None => return Err("Use a Deezer playlist or album link.".into()),
    };
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err("Use a Deezer playlist or album link.".into());
    }
    let info = net::get_json(&format!("https://api.deezer.com/{kind}/{id}"))?;
    if let Some(e) = info["error"]["message"].as_str() {
        return Err(format!("Deezer: {e}"));
    }
    let name = info["title"].as_str().unwrap_or("Deezer playlist").to_string();
    let album_cover = info["cover_medium"].as_str().map(str::to_owned);
    let mut hits = Vec::new();
    let mut index = 0;
    loop {
        let page = net::get_json(&format!("https://api.deezer.com/{kind}/{id}/tracks?index={index}&limit=100"))?;
        let list = page["data"].as_array().cloned().unwrap_or_default();
        for t in &list {
            let Some(title) = t["title"].as_str() else { continue };
            let thumb = t["album"]["cover_medium"].as_str().map(str::to_owned).or(album_cover.clone());
            let album = t["album"]["title"].as_str().map_or_else(|| if kind == "album" { name.clone() } else { String::new() }, str::to_owned);
            hits.push(by_name(
                format!("dz:{}", t["id"].as_u64().unwrap_or(0)),
                title.to_string(),
                t["artist"]["name"].as_str().unwrap_or("").to_string(),
                album,
                t["duration"].as_f64().map(|d| d as f32),
                thumb,
            ));
        }
        index += list.len();
        if list.is_empty() || page["next"].is_null() || index >= 2000 {
            break;
        }
    }
    if hits.is_empty() {
        return Err("The playlist is empty or private.".into());
    }
    Ok(Imported { name, hits })
}

/// Apple Music playlists and albums, read from the public web page.
fn import_apple(url: &str) -> Result<Imported, String> {
    let html = net::get_text(url)?;
    let start = html.find("id=\"serialized-server-data\"").ok_or("Apple Music page changed; cannot read it.")?;
    let body = &html[start..];
    let body = &body[body.find('>').ok_or("Apple Music page changed")? + 1..];
    let body = &body[..body.find("</script>").ok_or("Apple Music page changed")?];
    let json: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let sections = json.pointer("/data/0/data/sections").and_then(Value::as_array).ok_or("Apple Music page changed; cannot read it.")?;
    let art = |v: &Value| v.pointer("/artwork/dictionary/url").and_then(Value::as_str).map(|u| u.replace("{w}x{h}bb.{f}", "300x300bb.jpg").replace("{w}", "300").replace("{h}", "300").replace("{f}", "jpg"));
    let header = sections.iter().find(|s| s["itemKind"] == "containerDetailHeaderLockup").and_then(|s| s["items"].get(0));
    let name = header.and_then(|h| h["title"].as_str()).unwrap_or("Apple Music playlist").replace('\u{fffd}', "'");
    let cover = header.and_then(art);
    let is_album = url.contains("/album/");
    let hits: Vec<Hit> = sections
        .iter()
        .filter(|s| s["itemKind"] == "trackLockup")
        .flat_map(|s| s["items"].as_array().cloned().unwrap_or_default())
        .filter_map(|t| {
            let title = t["title"].as_str()?.to_string();
            let id = t["id"].as_str().unwrap_or(&title).rsplit(' ').next().unwrap_or("").to_string();
            Some(by_name(
                format!("am:{id}"),
                title,
                t["artistName"].as_str().unwrap_or("").to_string(),
                if is_album { name.clone() } else { String::new() },
                t["duration"].as_f64().map(|ms| (ms / 1000.0) as f32),
                art(&t).or(cover.clone()),
            ))
        })
        .collect();
    if hits.is_empty() {
        return Err("No songs found on that Apple Music page.".into());
    }
    Ok(Imported { name, hits })
}

/// Turns `search:<text>` into a YouTube Music watch URL (first song result).
pub fn resolve(url: &str) -> Result<String, String> {
    match url.strip_prefix("search:") {
        Some(q) => ytm_search(q)?
            .into_iter()
            .next()
            .map(|h| h.meta.remote.url)
            .ok_or_else(|| format!("No match on YouTube Music for \u{201C}{q}\u{201D}")),
        None => Ok(url.to_string()),
    }
}

#[cfg(test)]
mod net_tests {
    #[test]
    #[ignore = "network"]
    fn imports() {
        for url in [
            "https://www.deezer.com/en/playlist/3155776842",
            "https://music.apple.com/us/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb",
            "https://music.apple.com/us/album/housewife/6822497770",
        ] {
            let r = super::import(url).unwrap();
            let h = &r.hits[0];
            println!("{url}\n  {} - {} songs; first: {} / {} / {:?} / {:?}", r.name, r.hits.len(), h.meta.title, h.meta.artist, h.meta.duration, h.meta.remote.thumb);
        }
    }
}
