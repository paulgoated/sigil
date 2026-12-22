//! What survives a restart: library, liked songs, playlists, history, effects, settings.
//! Saved as JSON in data\library.json next to Sigil.exe.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::fx::FxSettings;
use crate::library::RemoteMeta;

use serde::{Deserialize, Serialize};

const MAX_RECENT: usize = 30;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    /// Folders shown as playlists, in the order they were added.
    pub folders: Vec<PathBuf>,
    /// Liked songs, newest first.
    pub liked: Vec<PathBuf>,
    /// Songs pinned to the sidebar under Liked songs, newest first (at most 50).
    pub pinned: Vec<PathBuf>,
    /// Recently played songs, newest first, no duplicates.
    pub recent: Vec<PathBuf>,
    pub volume: f32,
    pub sort_alphabetical: bool,
    pub right_panel: bool,
    /// Streamed songs referenced by liked, recent or playlists, by library key.
    pub remote: HashMap<PathBuf, RemoteMeta>,
    pub playlists: Vec<SavedPlaylist>,
    pub next_playlist_id: u64,
    pub fx: FxSettings,
    pub custom_presets: Vec<(String, FxSettings)>,
    pub accent: usize,
    pub dark_bg: bool,
    pub visualizer: bool,
    pub ambient: bool,
    pub discord: bool,
    pub discord_client_id: String,
    pub lastfm: LastFm,
    /// Searches typed in the search overlay, newest first.
    pub recent_searches: Vec<String>,
    pub prefs: Prefs,
}

/// Options from the Settings dialog, mirroring Riff's.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub ui_scale: f32,
    pub reduce_motion: bool,
    pub no_hand_cursor: bool,
    pub bar_wave: bool,
    pub play_button_bg: bool,
    pub home_button: bool,
    pub np_title_center: bool,
    pub always_show_times: bool,
    pub show_credits: bool,
    pub track_numbers: bool,
    pub source_logo: bool,
    pub album_column: bool,
    pub save_sound: bool,
    pub lyrics_online: bool,
    pub lyrics_autoscroll: bool,
    pub discord_artist: bool,
    pub cache_mb: u32,
    /// 0 best, 1 normal (about 160 kbps), 2 data saver.
    pub quality: u8,
    pub jump_back_in: bool,
    pub daily_mix: bool,
    /// Plays similar songs after the last one in the queue.
    pub autoplay: bool,
    /// Lyric highlight: 0 whole lines, 1 word by word, 2 letter by letter.
    pub lyrics_mode: u8,
    /// Now Playing shows only the cover ("Hide text").
    pub np_hide_text: bool,
    /// Seconds songs overlap when one ends and the next begins (0 = off).
    pub crossfade: f32,
    /// Closing the window keeps Sigil playing in the tray.
    pub close_to_tray: bool,
    /// Media keys and Ctrl+Alt shortcuts work when Sigil is in the background.
    pub global_shortcuts: bool,
    /// Look for a new version each time Sigil starts.
    pub update_check: bool,
    /// Show a translation under each lyric line.
    pub lyrics_translate: bool,
    /// Index into `lyrics::LANGS`.
    pub translate_to: usize,
    /// 0 none, 1 mesh gradient from the cover, 2 picture.
    pub background: u8,
    pub bg_image: Option<PathBuf>,
    /// How much the background is darkened, 0..1.
    pub bg_dim: f32,
    /// Active custom theme, if any.
    pub theme: Option<CustomTheme>,
    /// Themes the user saved.
    pub saved_themes: Vec<CustomTheme>,
}

/// A color theme: accent, window background and panel surface.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomTheme {
    pub name: String,
    pub accent: [u8; 3],
    pub base: [u8; 3],
    pub surface: [u8; 3],
}

impl CustomTheme {
    pub fn colors(&self) -> [[u8; 3]; 3] {
        [self.accent, self.base, self.surface]
    }

    /// Built-in themes offered next to the user's own.
    pub fn presets() -> Vec<CustomTheme> {
        let t = |name: &str, accent: [u8; 3], base: [u8; 3], surface: [u8; 3]| CustomTheme { name: name.into(), accent, base, surface };
        vec![
            t("Midnight", [0x8A, 0xB4, 0xFF], [0x07, 0x0B, 0x18], [0x10, 0x16, 0x2A]),
            t("Ocean", [0x2E, 0xD3, 0xC8], [0x04, 0x14, 0x18], [0x0B, 0x22, 0x28]),
            t("Forest", [0x7E, 0xD9, 0x57], [0x07, 0x12, 0x0A], [0x10, 0x1F, 0x14]),
            t("Sakura", [0xFF, 0x8F, 0xB8], [0x17, 0x0A, 0x10], [0x26, 0x14, 0x1C]),
            t("Ember", [0xFF, 0x8A, 0x3D], [0x16, 0x0B, 0x06], [0x24, 0x15, 0x0D]),
            t("Mono", [0xE8, 0xE8, 0xE8], [0x00, 0x00, 0x00], [0x16, 0x16, 0x16]),
        ]
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            ui_scale: 1.0,
            reduce_motion: false,
            no_hand_cursor: false,
            bar_wave: true,
            play_button_bg: false,
            home_button: true,
            np_title_center: false,
            always_show_times: false,
            show_credits: true,
            track_numbers: false,
            source_logo: true,
            album_column: true,
            save_sound: true,
            lyrics_online: true,
            lyrics_autoscroll: true,
            discord_artist: true,
            cache_mb: 600,
            quality: 0,
            jump_back_in: true,
            daily_mix: true,
            autoplay: true,
            lyrics_mode: 0,
            np_hide_text: false,
            crossfade: 0.0,
            close_to_tray: false,
            global_shortcuts: true,
            update_check: true,
            lyrics_translate: false,
            translate_to: 0,
            background: 0,
            bg_image: None,
            bg_dim: 0.45,
            theme: None,
            saved_themes: Vec::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SavedPlaylist {
    pub id: u64,
    pub name: String,
    pub tracks: Vec<PathBuf>,
    #[serde(default)]
    pub source_url: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LastFm {
    pub api_key: String,
    pub secret: String,
    pub user: String,
    pub session: String,
    pub enabled: bool,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            liked: Vec::new(),
            pinned: Vec::new(),
            recent: Vec::new(),
            volume: 0.8,
            sort_alphabetical: true,
            right_panel: true,
            remote: HashMap::new(),
            playlists: Vec::new(),
            next_playlist_id: 1,
            fx: FxSettings::default(),
            custom_presets: Vec::new(),
            accent: 0,
            dark_bg: false,
            visualizer: true,
            ambient: true,
            discord: true,
            discord_client_id: crate::discord::DEFAULT_CLIENT_ID.to_string(),
            lastfm: LastFm::default(),
            recent_searches: Vec::new(),
            prefs: Prefs::default(),
        }
    }
}

/// `data\library.json` next to Sigil.exe; %APPDATA%\sigil when that folder cannot be made.
/// AppData is not the first choice because Windows redirects it for programs started by
/// a packaged (MSIX) app, so the library would differ depending on who launched Sigil.
fn file() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("data")));
    let dir = match beside.filter(|d| std::fs::create_dir_all(d).is_ok()) {
        Some(dir) => dir,
        None => PathBuf::from(std::env::var_os("APPDATA")?).join("sigil"),
    };
    Some(dir.join("library.json"))
}

impl Store {
    /// A missing file gives an empty library. A file that cannot be read is retried
    /// (another program may hold it for a moment); if it stays unreadable it is copied
    /// aside first, so the empty library saved later never replaces the user's data.
    pub fn load() -> Self {
        let Some(path) = file() else { return Self::default() };
        if !path.exists() {
            return Self::default();
        }
        let mut last_err = String::new();
        for _ in 0..20 {
            match std::fs::read(&path) {
                Ok(b) => match serde_json::from_slice(&b) {
                    Ok(store) => return store,
                    Err(e) => last_err = e.to_string(),
                },
                Err(e) => last_err = e.to_string(),
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let aside = path.with_file_name(format!("library.unreadable-{stamp}.json"));
        let _ = std::fs::copy(&path, &aside);
        eprintln!("library.json could not be loaded ({last_err}); copied to {}", aside.display());
        Self::default()
    }

    /// Writes to a temp file first so a crash mid-write cannot corrupt the library.
    pub fn save(&mut self) -> Result<(), String> {
        self.prune_remote();
        let path = file().ok_or("Folder data tidak ditemukan")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    pub fn is_liked(&self, path: &PathBuf) -> bool {
        self.liked.contains(path)
    }

    pub fn toggle_like(&mut self, path: &PathBuf) {
        if let Some(i) = self.liked.iter().position(|p| p == path) {
            self.liked.remove(i);
        } else {
            self.liked.insert(0, path.clone());
        }
    }

    /// Remembers a search; earlier prefixes of it (typed on the way) are dropped.
    pub fn push_search(&mut self, q: &str) {
        let low = q.to_lowercase();
        self.recent_searches.retain(|r| !low.starts_with(&r.to_lowercase()));
        self.recent_searches.insert(0, q.to_string());
        self.recent_searches.truncate(8);
    }

    pub fn push_recent(&mut self, path: &PathBuf) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.clone());
        self.recent.truncate(MAX_RECENT);
    }
}

impl Store {
    /// Drops saved metadata no list refers to any more.
    fn prune_remote(&mut self) {
        let used: std::collections::HashSet<&PathBuf> = self
            .liked
            .iter()
            .chain(&self.recent)
            .chain(self.playlists.iter().flat_map(|p| &p.tracks))
            .collect();
        self.remote.retain(|k, _| used.contains(k));
    }

    pub fn playlist_mut(&mut self, id: u64) -> Option<&mut SavedPlaylist> {
        self.playlists.iter_mut().find(|p| p.id == id)
    }

    pub fn new_playlist(&mut self, name: String, tracks: Vec<PathBuf>, source_url: Option<String>) -> u64 {
        let id = self.next_playlist_id.max(1);
        self.next_playlist_id = id + 1;
        self.playlists.push(SavedPlaylist { id, name, tracks, source_url });
        id
    }
}

