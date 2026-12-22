//! Local library: folder scan and tag reading.

use std::path::{Path, PathBuf};
use std::time::Duration;

use lofty::prelude::*;
use serde::{Deserialize, Serialize};

/// Formats Sigil plays from disk (same list as the original app).
const AUDIO_EXTENSIONS: &[&str] = &["flac", "wav", "mp3", "ogg", "m4a"];

#[derive(Clone, Debug)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_no: Option<u32>,
    pub year: Option<String>,
    /// (name, role) pairs from the tags, shown under "Credits".
    pub credits: Vec<(String, &'static str)>,
    pub duration: Option<Duration>,
    /// Set for streamed songs (YouTube Music, SoundCloud); `path` then holds a key like `yt:ID`.
    pub remote: Option<Remote>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Source {
    YouTube,
    SoundCloud,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::YouTube => "YouTube Music",
            Source::SoundCloud => "SoundCloud",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Remote {
    pub source: Source,
    /// Page URL for yt-dlp, or `search:<text>` for a song found by name when played.
    pub url: String,
    pub thumb: Option<String>,
}

/// A streamed song as saved in the library file (liked, history, playlists).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteMeta {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration: Option<f32>,
    pub remote: Remote,
}

impl RemoteMeta {
    /// The library key: stable per source and id.
    pub fn key(&self, id: &str) -> PathBuf {
        let prefix = match self.remote.source {
            Source::YouTube => "yt",
            Source::SoundCloud => "sc",
        };
        PathBuf::from(format!("{prefix}:{id}"))
    }

    pub fn to_track(&self, key: PathBuf) -> Track {
        Track {
            path: key,
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            track_no: None,
            year: None,
            credits: Vec::new(),
            duration: self.duration.filter(|d| *d > 0.0).map(Duration::from_secs_f32),
            remote: Some(self.remote.clone()),
        }
    }
}

impl Track {
    pub fn meta(&self) -> Option<RemoteMeta> {
        Some(RemoteMeta {
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            duration: self.duration.map(|d| d.as_secs_f32()),
            remote: self.remote.clone()?,
        })
    }

    pub fn source(&self) -> Option<Source> {
        self.remote.as_ref().map(|r| r.source)
    }

    pub fn read(path: PathBuf) -> Self {
        let fallback_title = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        let mut track = Track {
            path,
            title: fallback_title,
            artist: String::new(),
            album: String::new(),
            track_no: None,
            year: None,
            credits: Vec::new(),
            duration: None,
            remote: None,
        };

        // Unreadable tags are not fatal: the file still plays with its file name as title.
        if let Ok(tagged) = lofty::read_from_path(&track.path) {
            let duration = tagged.properties().duration();
            if !duration.is_zero() {
                track.duration = Some(duration);
            }
            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                if let Some(t) = tag.title().filter(|t| !t.trim().is_empty()) {
                    track.title = t.into_owned();
                }
                if let Some(a) = tag.artist() {
                    track.artist = a.into_owned();
                }
                if let Some(a) = tag.album() {
                    track.album = a.into_owned();
                }
                track.track_no = tag.track();
                track.year = tag
                    .get_string(ItemKey::Year)
                    .or_else(|| tag.get_string(ItemKey::RecordingDate))
                    .map(|d| d.chars().take(4).collect());
                for (key, role) in [
                    (ItemKey::Lyricist, "Lyricist"),
                    (ItemKey::Composer, "Composer"),
                    (ItemKey::Producer, "Producer"),
                ] {
                    for name in tag.get_strings(key) {
                        if !name.trim().is_empty() {
                            track.credits.push((name.trim().to_owned(), role));
                        }
                    }
                }
            }
        }
        track
    }

    /// Case-insensitive match against title, artist and album. `query` must be lowercase.
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || self.title.to_lowercase().contains(query)
            || self.artist.to_lowercase().contains(query)
            || self.album.to_lowercase().contains(query)
    }
}

/// Recursively finds audio files under `root` and reads their tags.
/// Sorted by artist, album, track number, then title.
pub fn scan(root: &Path) -> Vec<Track> {
    let mut files = Vec::new();
    collect_audio_files(root, &mut files);

    let mut tracks: Vec<Track> = files.into_iter().map(Track::read).collect();
    tracks.sort_by(|a, b| {
        a.artist
            .to_lowercase()
            .cmp(&b.artist.to_lowercase())
            .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
            .then_with(|| a.track_no.unwrap_or(u32::MAX).cmp(&b.track_no.unwrap_or(u32::MAX)))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    tracks
}

fn collect_audio_files(dir: &Path, out: &mut Vec<PathBuf>) {
    // Unreadable directories are skipped, not fatal.
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_audio_files(&path, out);
        } else if is_audio_file(&path) {
            out.push(path);
        }
    }
}

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| AUDIO_EXTENSIONS.iter().any(|a| a.eq_ignore_ascii_case(ext)))
}
