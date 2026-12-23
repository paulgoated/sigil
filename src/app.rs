//! App state and behavior. Panels push `Action`s; `apply` runs them after the frame is drawn.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Id, Key, Rect, Ui, pos2};

use crate::cover::{Cover, CoverCache};
use crate::discord;
use crate::engine::Engine;
use crate::fx::FxSettings;
use crate::library::{self, Source, Track};
use crate::vibe;
use crate::lyrics::Lyrics;
use crate::online::{self, Hit, Imported};
use crate::store::Store;
use crate::tools;
use crate::updater;
use crate::stream::{self, Download, PcmStream};

pub const BOTTOM_BAR_H: f32 = 84.0;
pub const LEFT_W: f32 = 340.0;
pub const RIGHT_W: f32 = 352.0;
pub const TOP_BAR_H: f32 = 44.0;
pub const GAP: f32 = 8.0;
const RESIZE_EDGE: f32 = 6.0;
/// Wait this long after the last keystroke before searching online.
const SEARCH_DELAY: f64 = 0.45;

#[derive(Clone, PartialEq)]
pub enum Page {
    Home,
    Liked,
    Folder(PathBuf),
    Playlist(u64),
    Mix(usize),
    Lyrics,
}

/// A "Daily Mix": songs like those of a few artists you play most (the original's buckets).
pub struct Mix {
    pub name: String,
    pub artists: String,
    pub songs: Vec<usize>,
}

/// Floating layers drawn over the main window.
#[derive(Clone, Copy, PartialEq)]
pub enum Overlay {
    None,
    Search,
    Audio,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
pub enum AudioTab {
    Enhance,
    Tempo,
    Effects,
    Eq,
    Sleep,
}

/// Sleep timer: pause at `until` (app clock seconds) or when the song ends.
#[derive(Clone, Copy)]
pub struct Sleep {
    pub until: f64,
    pub total: f64,
    pub track_end: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum RightView {
    NowPlaying,
    Queue,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Repeat {
    Off,
    All,
    One,
}

#[derive(Clone, Copy, PartialEq)]
pub enum SearchTab {
    Online(Source),
    Library,
}

pub enum SearchState {
    Loading,
    Done(Vec<usize>),
    Failed(String),
}

pub enum LyricsState {
    Loading,
    Ready(Lyrics),
    Failed(String),
}

pub enum Modal {
    Import { url: String, busy: bool, error: Option<String> },
    NewPlaylist { name: String, add: Option<usize> },
    Rename { id: u64, name: String },
    /// Offers to download the missing tools, then plays this queue position.
    Tools { pos: usize },
}

/// A library folder, shown as a playlist.
pub struct Playlist {
    pub folder: PathBuf,
    pub name: String,
    /// Indices into `SigilApp::songs`.
    pub tracks: Vec<usize>,
    pub scanning: bool,
}

enum Job {
    Search { query: String, source: Source, result: Result<Vec<Hit>, String> },
    Lyrics { key: PathBuf, result: Result<Lyrics, String> },
    Translation { key: (PathBuf, usize), result: Result<Vec<String>, String> },
    Import { url: String, result: Result<Imported, String> },
    LastfmLogin(Result<(String, String), String>),
    Lastfm(Result<(), String>),
    /// `quiet` checks (at start) only speak up when there is something new.
    UpdateCheck { quiet: bool, result: Result<Option<updater::Release>, String> },
    UpdateInstalled(Result<String, String>),
    /// What the tool installer does now; `Idle` when it is done.
    Tools(tools::State),
    Mixes { day: i64, mixes: Vec<(Vec<String>, Vec<Hit>)> },
    /// Similar songs for the end of the queue; `from` is (current song, queue length) when asked.
    Autoplay { from: (usize, usize), hits: Vec<Hit> },
}

/// A streamed song waiting for enough audio to start.
struct Pending {
    pos: usize,
    dl: Download,
}

/// Listening time of the current song, for Last.fm's scrobble rule.
struct Listen {
    song: usize,
    started: i64,
    seconds: f32,
    scrobbled: bool,
}

pub enum Action {
    /// Replace the queue with `list` and play `list[pos]`.
    PlayList(Vec<usize>, usize),
    ShufflePlay(Vec<usize>),
    PlayQueuePos(usize),
    TogglePlay,
    Next,
    Previous,
    ToggleShuffle,
    CycleRepeat,
    ToggleLike(usize),
    Navigate(Page),
    Back,
    Forward,
    AddFolder,
    RemoveFolder(PathBuf),
    SetCarousel(usize),
    ShowRight(RightView),
    ToggleMute,
    SetVolume(f32, bool),
    Seek(f32),
    RevealFile(usize),
    AddToQueue(usize),
    PlayNext(usize),
    RemoveFromQueue(usize),
    AddToPlaylist(usize, u64),
    RemoveFromPlaylist(u64, usize),
    CreatePlaylist(String, Option<usize>),
    DeletePlaylist(u64),
    RenamePlaylist(u64, String),
    Import(String),
    OpenModal(Modal),
    CloseModal,
    SetFx(FxSettings, bool),
    SetSearchTab(SearchTab),
    SearchNow,
    ToggleLyrics,
    LastfmLogin(String, String),
    LastfmLogout,
    Save,
    ClearCache,
    CheckUpdate,
    InstallUpdate(updater::Release),
    InstallTools(Vec<&'static tools::Tool>),
    RestartForUpdate,
    Toast(String),
    RefreshMixes,
    ToggleKaraoke,
    ToggleMini,
    /// Pins the song to the sidebar, or unpins it.
    TogglePin(usize),
    RefetchLyrics,
    CreatePlaylistFrom(String, Vec<usize>),
    ExportPlaylists,
    ImportPlaylists,
    /// A CSV playlist exported from Spotify or another app.
    ImportCsv,
}

pub struct SigilApp {
    pub engine: Option<Engine>,
    pub store: Store,
    /// Every known song; indices stay valid because songs are only appended.
    pub songs: Vec<Track>,
    by_path: HashMap<PathBuf, usize>,
    missing: HashSet<PathBuf>,
    pub playlists: Vec<Playlist>,
    scan_tx: Sender<(PathBuf, Vec<Track>)>,
    scan_rx: Receiver<(PathBuf, Vec<Track>)>,
    jobs_tx: Sender<Job>,
    jobs_rx: Receiver<Job>,
    pub covers: CoverCache,

    pub page: Page,
    back: Vec<Page>,
    forward: Vec<Page>,
    pub search: String,
    pending_query: (String, f64),
    pub online_query: String,
    pub online: HashMap<Source, SearchState>,
    pub search_tab: SearchTab,
    pub lib_search: Option<String>,
    pub carousel: usize,
    pub right_view: RightView,
    pub modal: Option<Modal>,
    pub overlay: Overlay,
    pub audio_tab: AudioTab,
    pub settings_tab: usize,
    pub sleep: Option<Sleep>,
    pub queue_recent: bool,
    /// Buttons that toggle the Audio popup this frame (clicks on them don't close it).
    pub audio_toggles: Vec<Rect>,
    pub mixes: Vec<Mix>,
    /// Karaoke view filling the whole Sigil window (not the screen).
    pub karaoke: bool,
    pub bg: crate::background::BgImage,
    pub mini: bool,
    /// Main window hidden in the tray.
    pub hidden: bool,
    quitting: bool,
    /// When the window went to the background (None while in front), and the last memory trim.
    background_since: Option<f64>,
    last_trim: f64,
    pub desktop: Option<crate::desktop::Desktop>,
    /// Day the mixes were built for, and whether a build is running.
    mix_day: i64,
    pub mix_loading: bool,
    mix_checked: f64,
    /// Autoplay: the (song, queue length) last asked for, and whether a request runs.
    autoplay_tried: Option<(usize, usize)>,
    pub autoplay_busy: bool,
    /// A short message at the bottom, and when it was first drawn.
    pub toast: Option<(String, Option<f64>)>,

    pub queue: Vec<usize>,
    pub queue_pos: Option<usize>,
    /// Queue positions played before, for "previous" in shuffle mode.
    history: Vec<usize>,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub muted: bool,
    /// Seek position (seconds) while the progress bar is dragged.
    pub seek_drag: Option<f32>,
    pending: Option<Pending>,
    downloads: HashMap<PathBuf, Download>,
    rng: u64,
    pub error: Option<String>,

    pub lyrics: Option<(PathBuf, LyricsState)>,
    /// Translated lines for (song, language); `None` while loading.
    pub translation: Option<((PathBuf, usize), Option<Vec<String>>)>,
    pub spectrum: Vec<f32>,
    discord: Option<Sender<discord::Msg>>,
    last_presence: Option<(Option<discord::Presence>, f64)>,
    listen: Option<Listen>,
    pub lastfm_busy: bool,
    pub lastfm_status: Option<String>,
    pub update: updater::State,
    pub tools: tools::State,
    started: Instant,
    last_time: f64,

    pub actions: Vec<Action>,
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Names of the lyric highlight modes, in `Prefs::lyrics_mode` order.
pub const LYRIC_MODES: [&str; 3] = ["Line", "Word", "Letter"];

impl SigilApp {
    /// Line -> Word -> Letter -> Line.
    pub fn next_lyrics_mode(&mut self) {
        self.store.prefs.lyrics_mode = (self.store.prefs.lyrics_mode + 1) % LYRIC_MODES.len() as u8;
        self.actions.push(Action::Save);
    }

    pub fn lyrics_mode_name(&self) -> &'static str {
        LYRIC_MODES[(self.store.prefs.lyrics_mode as usize).min(LYRIC_MODES.len() - 1)]
    }

    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut store = Store::load();
        if !store.prefs.save_sound {
            store.fx = crate::fx::FxSettings::default();
        }
        stream::CACHE_MB.store(store.prefs.cache_mb, std::sync::atomic::Ordering::Relaxed);
        stream::QUALITY.store(store.prefs.quality, std::sync::atomic::Ordering::Relaxed);
        cc.egui_ctx.set_zoom_factor(store.prefs.ui_scale);
        crate::theme::apply(&cc.egui_ctx);
        crate::theme::set_accent(store.accent);
        crate::theme::set_custom(store.prefs.theme.as_ref().map(|t| t.colors()));
        let (engine, error) = match Engine::new(&store.fx) {
            Ok(e) => {
                e.set_crossfade(store.prefs.crossfade);
                (Some(e), None)
            }
            Err(e) => (None, Some(e)),
        };
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        let (scan_tx, scan_rx) = mpsc::channel();
        let (jobs_tx, jobs_rx) = mpsc::channel();
        let discord = store.discord.then(|| discord::spawn(store.discord_client_id.clone()));
        std::thread::spawn(stream::trim_cache);

        let mut app = Self {
            engine,
            store,
            songs: Vec::new(),
            by_path: HashMap::new(),
            missing: HashSet::new(),
            playlists: Vec::new(),
            scan_tx,
            scan_rx,
            jobs_tx,
            jobs_rx,
            covers: CoverCache::default(),
            page: Page::Home,
            back: Vec::new(),
            forward: Vec::new(),
            search: String::new(),
            pending_query: (String::new(), 0.0),
            online_query: String::new(),
            online: HashMap::new(),
            search_tab: SearchTab::Online(Source::YouTube),
            lib_search: None,
            carousel: 0,
            right_view: RightView::NowPlaying,
            modal: None,
            overlay: Overlay::None,
            audio_tab: AudioTab::Tempo,
            settings_tab: 0,
            sleep: None,
            queue_recent: false,
            audio_toggles: Vec::new(),
            mixes: Vec::new(),
            karaoke: false,
            bg: Default::default(),
            translation: None,
            mini: false,
            hidden: false,
            quitting: false,
            background_since: None,
            last_trim: 0.0,
            desktop: None,
            mix_day: -1,
            mix_loading: false,
            mix_checked: -10.0,
            autoplay_tried: None,
            autoplay_busy: false,
            toast: None,
            queue: Vec::new(),
            queue_pos: None,
            history: Vec::new(),
            shuffle: false,
            repeat: Repeat::Off,
            muted: false,
            seek_drag: None,
            pending: None,
            downloads: HashMap::new(),
            rng: seed | 1,
            error,
            lyrics: None,
            spectrum: vec![0.0; 48],
            discord,
            last_presence: None,
            listen: None,
            lastfm_busy: false,
            lastfm_status: None,
            update: updater::State::Idle,
            tools: tools::State::Idle,
            started: Instant::now(),
            last_time: 0.0,
            actions: Vec::new(),
        };
        app.apply_volume();
        if app.store.prefs.update_check {
            app.check_update(true, &cc.egui_ctx);
        }

        for folder in app.store.folders.clone() {
            app.start_scan(folder, &cc.egui_ctx);
        }
        // `sigil <folder>` adds that folder on start.
        if let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) {
            app.add_folder(folder, &cc.egui_ctx);
        }
        app
    }

    // ---------------------------------------------------------------- library

    fn start_scan(&mut self, folder: PathBuf, ctx: &egui::Context) {
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| folder.display().to_string());
        self.playlists.push(Playlist { folder: folder.clone(), name, tracks: Vec::new(), scanning: true });

        let tx = self.scan_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tracks = library::scan(&folder);
            let _ = tx.send((folder, tracks));
            ctx.request_repaint();
        });
    }

    fn add_folder(&mut self, folder: PathBuf, ctx: &egui::Context) {
        if !self.store.folders.contains(&folder) {
            self.store.folders.push(folder.clone());
            self.save();
            self.start_scan(folder.clone(), ctx);
        }
        self.navigate(Page::Folder(folder));
    }

    fn poll_scans(&mut self) {
        while let Ok((folder, tracks)) = self.scan_rx.try_recv() {
            let indices: Vec<usize> = tracks.into_iter().map(|t| self.intern(t)).collect();
            if let Some(p) = self.playlists.iter_mut().find(|p| p.folder == folder) {
                p.tracks = indices;
                p.scanning = false;
            }
        }
    }

    fn intern(&mut self, track: Track) -> usize {
        if let Some(&i) = self.by_path.get(&track.path) {
            self.songs[i] = track;
            return i;
        }
        let i = self.songs.len();
        self.by_path.insert(track.path.clone(), i);
        self.songs.push(track);
        i
    }

    fn intern_hit(&mut self, hit: Hit) -> usize {
        if let Some(&i) = self.by_path.get(&hit.key) {
            return i;
        }
        let track = hit.meta.to_track(hit.key);
        self.intern(track)
    }

    /// Song index for a saved key; reads the file if no scan has found it yet.
    fn song_for(&mut self, path: &PathBuf) -> Option<usize> {
        if let Some(&i) = self.by_path.get(path) {
            return Some(i);
        }
        if let Some(meta) = self.store.remote.get(path) {
            let track = meta.to_track(path.clone());
            return Some(self.intern(track));
        }
        if self.missing.contains(path) || !path.is_file() {
            self.missing.insert(path.clone());
            return None;
        }
        Some(self.intern(Track::read(path.clone())))
    }

    /// Saves a streamed song's metadata so lists referring to it survive a restart.
    fn remember(&mut self, song: usize) {
        if let Some(meta) = self.songs.get(song).and_then(|t| t.meta()) {
            let key = self.songs[song].path.clone();
            self.store.remote.insert(key, meta);
        }
    }

    pub fn pinned_songs(&mut self) -> Vec<usize> {
        let paths = self.store.pinned.clone();
        paths.iter().filter_map(|p| self.song_for(p)).collect()
    }

    pub fn liked_songs(&mut self) -> Vec<usize> {
        let paths = self.store.liked.clone();
        paths.iter().filter_map(|p| self.song_for(p)).collect()
    }

    pub fn saved_playlist(&mut self, id: u64) -> Vec<usize> {
        let paths = self.store.playlists.iter().find(|p| p.id == id).map(|p| p.tracks.clone()).unwrap_or_default();
        paths.iter().filter_map(|p| self.song_for(p)).collect()
    }

    /// App clock: seconds since Sigil started. egui's own time stands still while the window is minimized.
    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// Animation length, or none with "Reduce motion".
    pub fn anim(&self, secs: f32) -> f32 {
        if self.store.prefs.reduce_motion { 0.0 } else { secs }
    }

    // ------------------------------------------------------------ daily mixes

    /// A saved song as a recommendation seed: (key, seed), or None when it has no artist or title.
    fn seed_for(&mut self, path: &PathBuf) -> Option<(String, vibe::Seed)> {
        let i = self.song_for(path)?;
        let t = &self.songs[i];
        if t.artist.trim().is_empty() || t.title.trim().is_empty() {
            return None;
        }
        let video_id = path.to_str().and_then(|p| p.strip_prefix("yt:")).map(str::to_owned);
        let seed = vibe::Seed { artist: t.artist.clone(), title: t.title.clone(), video_id, weight: 0.0 };
        Some((vibe::track_key(&t.artist, &t.title), seed))
    }

    /// Your taste as weighted songs, heaviest first (the original's `computeTasteProfile`):
    /// liked songs 3 + 2.5 for the newest, played songs fading with age, saved playlists 1.5.
    fn taste(&mut self) -> Vec<vibe::Seed> {
        let mut order: Vec<String> = Vec::new();
        let mut map: HashMap<String, vibe::Seed> = HashMap::new();
        let mut add = |app: &mut Self, path: &PathBuf, w: f32| {
            let Some((key, seed)) = app.seed_for(path) else { return };
            let e = map.entry(key.clone()).or_insert_with(|| {
                order.push(key);
                seed
            });
            e.weight += w;
        };
        for (i, p) in self.store.liked.clone().iter().enumerate() {
            add(self, p, 3.0 + 2.5 * 0.95f32.powi(i as i32));
        }
        for (i, p) in self.store.recent.clone().iter().enumerate() {
            add(self, p, 0.94f32.powi(i as i32));
        }
        let mut in_playlist = HashSet::new();
        for pl in self.store.playlists.clone() {
            for p in pl.tracks.iter().take(60) {
                if in_playlist.insert(p.clone()) {
                    add(self, p, 1.5);
                }
            }
        }
        let mut seeds: Vec<vibe::Seed> = order.into_iter().filter_map(|k| map.remove(&k)).collect();
        seeds.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        seeds
    }

    /// Splits your top artists over up to five mixes, round robin (the original's `planMixes`).
    fn plan_mixes(&mut self, day: i64) -> Vec<(Vec<String>, Vec<vibe::Seed>)> {
        let mut rng = vibe::Rng::new((day as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut artists: Vec<(String, Vec<vibe::Seed>, f32)> = Vec::new();
        for seed in self.taste().into_iter().take(40) {
            let norm = vibe::norm_artist(&main_artist(&seed.artist));
            if norm.is_empty() {
                continue;
            }
            match artists.iter_mut().find(|a| vibe::norm_artist(&main_artist(&a.0)) == norm) {
                Some(a) => a.1.push(seed),
                None => artists.push((main_artist(&seed.artist), vec![seed], 0.0)),
            }
        }
        for a in &mut artists {
            rng.shuffle(&mut a.1);
            a.1.truncate(2);
            a.2 = a.1.iter().map(|s| s.weight).sum();
        }
        artists.sort_by(|a, b| b.2.total_cmp(&a.2));
        artists.truncate(28);
        let mut jittered: Vec<(f32, (String, Vec<vibe::Seed>, f32))> = artists.into_iter().map(|a| (a.2 * (0.65 + rng.unit() * 0.7), a)).collect();
        jittered.sort_by(|a, b| b.0.total_cmp(&a.0));
        let n = jittered.len();
        if n == 0 {
            return Vec::new();
        }
        let buckets = if n >= 4 { (n / 2).min(5) } else { n };
        let mut plans: Vec<(Vec<String>, Vec<vibe::Seed>)> = vec![(Vec::new(), Vec::new()); buckets];
        for (rank, (_, (name, seeds, _))) in jittered.into_iter().enumerate() {
            let b = &mut plans[rank % buckets];
            b.0.push(name);
            b.1.extend(seeds);
        }
        for b in &mut plans {
            b.1.truncate(6);
        }
        plans
    }

    /// Keys of songs you know already, which recommendations leave out.
    fn heard_keys(&mut self, recent: usize, liked: usize) -> HashSet<String> {
        let mut paths: Vec<PathBuf> = self.store.recent.iter().take(recent).cloned().collect();
        paths.extend(self.store.liked.iter().take(liked).cloned());
        paths.iter().filter_map(|p| self.seed_for(p)).map(|(k, _)| k).collect()
    }

    fn update_mixes(&mut self, ctx: &egui::Context, now: f64) {
        let day = now_unix() / 86_400;
        if !self.store.prefs.daily_mix || self.mix_loading || self.mix_day == day || now - self.mix_checked < 5.0 {
            return;
        }
        self.mix_checked = now;
        // Like the original: mixes need at least five songs of yours to go on.
        if self.taste().len() < 5 {
            return;
        }
        let plans = self.plan_mixes(day);
        if plans.is_empty() {
            return;
        }
        let heard = self.heard_keys(30, 25);
        self.mix_loading = true;
        let tx = self.jobs_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut used = heard;
            let mut mixes = Vec::new();
            for (i, (artists, seeds)) in plans.into_iter().enumerate() {
                let mut rng = vibe::Rng::new((day as u64) ^ ((i as u64 + 1) << 32));
                let hits = vibe::recommend(&seeds, &used, 16, &mut rng);
                // Songs in one mix stay out of the others.
                if hits.len() >= 4 {
                    used.extend(hits.iter().map(|h| vibe::track_key(&h.meta.artist, &h.meta.title)));
                    mixes.push((artists, hits));
                }
            }
            let _ = tx.send(Job::Mixes { day, mixes });
            ctx.request_repaint();
        });
    }

    fn make_mix(&mut self, i: usize, artists: Vec<String>, hits: Vec<Hit>) -> Mix {
        let songs = hits.into_iter().map(|h| self.intern_hit(h)).collect();
        Mix { name: format!("Daily Mix {}", i + 1), artists: artists.join(", "), songs }
    }

    /// Autoplay: when the last song of the queue starts, fetch similar songs to follow it.
    fn update_autoplay(&mut self, ctx: &egui::Context) {
        if !self.store.prefs.autoplay || self.autoplay_busy || self.shuffle || self.repeat != Repeat::Off {
            return;
        }
        let Some(pos) = self.queue_pos else { return };
        if pos + 1 != self.queue.len() {
            return;
        }
        let from = (self.queue[pos], self.queue.len());
        if self.autoplay_tried == Some(from) {
            return;
        }
        self.autoplay_tried = Some(from);
        // The current song leads; a few earlier songs of the queue keep the mood.
        let mut seeds = Vec::new();
        let mut paths: Vec<PathBuf> = vec![self.songs[from.0].path.clone()];
        paths.extend(self.queue.iter().take(pos).rev().take(3).map(|&s| self.songs[s].path.clone()));
        for (n, p) in paths.iter().enumerate() {
            if let Some((_, mut seed)) = self.seed_for(p) {
                seed.weight = if n == 0 { 3.0 } else { 1.0 };
                seeds.push(seed);
            }
        }
        if seeds.is_empty() {
            return;
        }
        let mut avoid = self.heard_keys(35, 0);
        let queued: Vec<PathBuf> = self.queue.iter().map(|&s| self.songs[s].path.clone()).collect();
        avoid.extend(queued.iter().filter_map(|p| self.seed_for(p)).map(|(k, _)| k));
        self.autoplay_busy = true;
        let tx = self.jobs_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let hits = vibe::recommend(&seeds, &avoid, 15, &mut vibe::Rng::from_time());
            let _ = tx.send(Job::Autoplay { from, hits });
            ctx.request_repaint();
        });
    }

    /// Adds up to ten autoplay songs if the queue is still where it was when they were asked for.
    fn append_autoplay(&mut self, from: (usize, usize), hits: Vec<Hit>) {
        let Some(pos) = self.queue_pos else { return };
        if !self.store.prefs.autoplay || self.queue.len() != from.1 || self.queue.get(pos) != Some(&from.0) {
            return;
        }
        let ended = pos + 1 == self.queue.len() && self.pending.is_none() && self.engine.as_ref().is_some_and(|e| e.is_finished());
        let mut known: HashSet<usize> = self.queue.iter().copied().collect();
        let added: Vec<usize> = hits.into_iter().map(|h| self.intern_hit(h)).filter(|s| known.insert(*s)).take(10).collect();
        if added.is_empty() {
            return;
        }
        self.queue.extend(added);
        // The last song ran out while we were fetching: carry on.
        if ended {
            self.play_pos(pos + 1);
        }
    }

    /// Recently played songs that are still known, newest first.
    pub fn recent_songs(&self) -> Vec<usize> {
        self.store.recent.iter().filter_map(|p| self.by_path.get(p).copied()).collect()
    }

    /// Items for "Jump back in": recent songs, else the first songs of the library.
    pub fn home_items(&mut self) -> Vec<usize> {
        let paths = self.store.recent.clone();
        let mut items: Vec<usize> = paths.iter().filter_map(|p| self.song_for(p)).take(12).collect();
        if items.is_empty() {
            items = self.playlists.iter().flat_map(|p| p.tracks.iter().copied()).take(12).collect();
        }
        items
    }

    /// Local songs (folders, liked, playlists) matching the search box.
    pub fn library_results(&mut self) -> Vec<usize> {
        let q = self.search.trim().to_lowercase();
        let mut seen = HashSet::new();
        let mut all: Vec<usize> = self.playlists.iter().flat_map(|p| p.tracks.iter().copied()).collect();
        all.extend(self.liked_songs());
        let ids: Vec<u64> = self.store.playlists.iter().map(|p| p.id).collect();
        for id in ids {
            all.extend(self.saved_playlist(id));
        }
        all.into_iter().filter(|&i| seen.insert(i) && self.songs[i].matches(&q)).collect()
    }

    pub fn search_results(&mut self) -> Vec<usize> {
        match self.search_tab {
            SearchTab::Library => self.library_results(),
            SearchTab::Online(src) => match self.online.get(&src) {
                Some(SearchState::Done(list)) => list.clone(),
                _ => Vec::new(),
            },
        }
    }

    pub fn is_liked(&self, song: usize) -> bool {
        self.songs.get(song).is_some_and(|t| self.store.is_liked(&t.path))
    }

    pub fn cover(&mut self, ctx: &egui::Context, song: usize) -> Option<Cover> {
        let t = self.songs.get(song)?;
        self.covers.get(ctx, t)
    }

    pub fn save(&mut self) {
        if let Err(e) = self.store.save() {
            self.error = Some(format!("Could not save library: {e}"));
        }
    }

    fn check_update(&mut self, quiet: bool, ctx: &egui::Context) {
        self.update = updater::State::Checking;
        let (tx, ctx) = (self.jobs_tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Job::UpdateCheck { quiet, result: updater::check() });
            ctx.request_repaint();
        });
    }

    fn toast(&mut self, msg: impl Into<String>, ctx: &egui::Context) {
        self.toast = Some((msg.into(), None));
        ctx.request_repaint();
    }

    // ----------------------------------------------------------------- search

    fn update_search(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let q = self.search.trim().to_string();
        if q != self.pending_query.0 {
            self.pending_query = (q.clone(), now);
        }
        if q.is_empty() || q == self.online_query {
            return;
        }
        if now - self.pending_query.1 < SEARCH_DELAY {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.start_search(q, ctx);
    }

    fn start_search(&mut self, q: String, ctx: &egui::Context) {
        self.online_query = q.clone();
        self.online.clear();
        for source in [Source::YouTube, Source::SoundCloud] {
            self.online.insert(source, SearchState::Loading);
            let tx = self.jobs_tx.clone();
            let ctx = ctx.clone();
            let query = q.clone();
            std::thread::spawn(move || {
                let result = online::search(source, &query);
                let _ = tx.send(Job::Search { query, source, result });
                ctx.request_repaint();
            });
        }
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        while let Ok(job) = self.jobs_rx.try_recv() {
            match job {
                Job::Search { query, source, result } => {
                    if query != self.online_query {
                        continue;
                    }
                    let state = match result {
                        Ok(hits) => SearchState::Done(hits.into_iter().map(|h| self.intern_hit(h)).collect()),
                        Err(e) => SearchState::Failed(e),
                    };
                    self.online.insert(source, state);
                }
                Job::Lyrics { key, result } => {
                    if self.lyrics.as_ref().is_some_and(|(k, _)| *k == key) {
                        self.lyrics = Some((key, result.map_or_else(LyricsState::Failed, LyricsState::Ready)));
                    }
                }
                Job::Translation { key, result } => {
                    if self.translation.as_ref().is_some_and(|(k, _)| *k == key) {
                        match result {
                            Ok(lines) => self.translation = Some((key, Some(lines))),
                            Err(e) => {
                                self.translation = Some((key, Some(Vec::new())));
                                self.toast(format!("Translation failed: {e}"), ctx);
                            }
                        }
                    }
                }
                Job::Import { url, result } => match result {
                    Ok(imported) => {
                        let mut keys = Vec::new();
                        for hit in imported.hits {
                            keys.push(hit.key.clone());
                            self.store.remote.insert(hit.key.clone(), hit.meta.clone());
                            self.intern_hit(hit);
                        }
                        let n = keys.len();
                        let id = self.store.new_playlist(imported.name.clone(), keys, (!url.is_empty()).then_some(url));
                        self.save();
                        self.modal = None;
                        self.navigate(Page::Playlist(id));
                        self.toast(imported.note.unwrap_or_else(|| format!("Imported {n} songs into \u{201C}{}\u{201D}", imported.name)), ctx);
                    }
                    Err(e) => {
                        if let Some(Modal::Import { busy, error, .. }) = &mut self.modal {
                            *busy = false;
                            *error = Some(e);
                        }
                    }
                },
                Job::Mixes { day, mixes } => {
                    self.mix_loading = false;
                    self.mix_day = day;
                    self.mixes = mixes.into_iter().enumerate().map(|(i, (artists, hits))| self.make_mix(i, artists, hits)).collect();
                    if let Page::Mix(i) = self.page {
                        if i >= self.mixes.len() {
                            self.page = Page::Home;
                        }
                    }
                }
                Job::Autoplay { from, hits } => {
                    self.autoplay_busy = false;
                    self.append_autoplay(from, hits);
                }
                Job::LastfmLogin(result) => {
                    self.lastfm_busy = false;
                    match result {
                        Ok((user, session)) => {
                            self.store.lastfm.user = user.clone();
                            self.store.lastfm.session = session;
                            self.store.lastfm.enabled = true;
                            self.lastfm_status = Some(format!("Connected as {user}"));
                            self.save();
                        }
                        Err(e) => self.lastfm_status = Some(format!("Login failed: {e}")),
                    }
                }
                Job::Lastfm(result) => {
                    if let Err(e) = result {
                        self.lastfm_status = Some(format!("Last.fm: {e}"));
                    }
                }
                Job::UpdateCheck { quiet, result } => {
                    self.update = match result {
                        Ok(Some(r)) => {
                            self.toast(format!("Sigil {} is available. Open Settings, About.", r.version), ctx);
                            updater::State::Available(r)
                        }
                        Ok(None) => updater::State::UpToDate,
                        Err(_) if quiet => updater::State::Idle,
                        Err(e) => updater::State::Failed(e),
                    }
                }
                Job::UpdateInstalled(result) => {
                    self.update = match result {
                        Ok(version) => updater::State::Installed(version),
                        Err(e) => updater::State::Failed(e),
                    }
                }
                Job::Tools(state) => {
                    self.tools = state;
                    if matches!(self.tools, tools::State::Idle) {
                        self.error = None;
                        self.toast("The tools are ready", ctx);
                        // Go on with what was waiting for them.
                        match &self.modal {
                            Some(Modal::Tools { pos }) => {
                                let pos = *pos;
                                self.modal = None;
                                self.play_pos(pos);
                            }
                            Some(Modal::Import { url, error: Some(e), .. }) if e == crate::net::TOOLS_MISSING => {
                                self.actions.push(Action::Import(url.trim().to_string()));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    // --------------------------------------------------------------- playback

    pub fn current(&self) -> Option<usize> {
        self.queue_pos.and_then(|p| self.queue.get(p).copied())
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current().and_then(|i| self.songs.get(i))
    }

    pub fn is_loading(&self) -> bool {
        self.pending.is_some()
    }

    pub fn is_playing(&self) -> bool {
        self.queue_pos.is_some() && self.pending.is_none() && self.engine.as_ref().is_some_and(|e| !e.is_paused() && !e.is_finished())
    }

    pub fn position(&self) -> f32 {
        if self.pending.is_some() {
            return 0.0;
        }
        self.engine
            .as_ref()
            .filter(|_| self.queue_pos.is_some())
            .map(|e| e.position().as_secs_f32())
            .unwrap_or(0.0)
    }

    /// False when the song at `pos` of the queue needs tools that are not there.
    fn can_play(&self, pos: usize) -> bool {
        let streamed = self.queue.get(pos).is_some_and(|&s| self.songs[s].remote.is_some());
        !streamed || crate::net::tools().can_stream()
    }

    fn play_pos(&mut self, pos: usize) {
        let Some(engine) = &self.engine else { return };
        let Some(&song) = self.queue.get(pos) else { return };
        let track = self.songs[song].clone();
        self.pending = None;
        if !self.can_play(pos) {
            if engine.is_finished() {
                // Or the queue would try this song again on every frame.
                engine.pause();
            }
            self.error = Some(crate::net::TOOLS_MISSING.into());
            self.modal.get_or_insert(Modal::Tools { pos });
            return;
        }
        match &track.remote {
            None => {
                if let Err(e) = engine.load(&track.path) {
                    self.error = Some(format!("{}: {e}", track.title));
                    return;
                }
            }
            Some(remote) => {
                engine.handoff();
                let reuse = self
                    .downloads
                    .get(&track.path)
                    .filter(|d| d.state.error().is_none())
                    .map(|d| Download { file: d.file.clone(), state: d.state.clone() });
                let dl = reuse.unwrap_or_else(|| {
                    // SoundCloud tracks can be DRM-locked: fall back to the same song on YouTube Music.
                    let fallback = (remote.source == Source::SoundCloud).then(|| format!("search:{} {}", track.artist, track.title));
                    let d = stream::download(&track.path, remote.url.clone(), fallback);
                    self.downloads.insert(track.path.clone(), Download { file: d.file.clone(), state: d.state.clone() });
                    d
                });
                self.pending = Some(Pending { pos, dl });
            }
        }
        if let Some(prev) = self.queue_pos.filter(|&p| p != pos) {
            self.history.push(prev);
        }
        self.queue_pos = Some(pos);
        self.seek_drag = None;
        self.error = None;
        self.remember(song);
        self.store.push_recent(&track.path);
        self.save();
        self.on_track_start(song);
    }

    /// Starts a streamed song once enough of it is downloaded.
    fn poll_pending(&mut self) {
        let Some(p) = &self.pending else { return };
        if let Some(err) = p.dl.state.error() {
            let title = self.current_track().map(|t| t.title.clone()).unwrap_or_default();
            self.error = Some(format!("{title}: {err}"));
            self.pending = None;
            return;
        }
        if !p.dl.state.ready() {
            return;
        }
        let total = self.queue.get(p.pos).and_then(|&s| self.songs[s].duration);
        match PcmStream::new(&p.dl, total) {
            Ok(stream) => {
                if let Some(e) = &self.engine {
                    e.load_stream(stream);
                }
            }
            Err(e) => self.error = Some(e),
        }
        self.pending = None;
    }

    /// Fetches the lyric translation when it is on and the song or language changed.
    fn update_translation(&mut self) {
        if !self.store.prefs.lyrics_translate {
            return;
        }
        let Some((path, LyricsState::Ready(l))) = &self.lyrics else { return };
        let key = (path.clone(), self.store.prefs.translate_to);
        if self.translation.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let lines: Vec<String> = if l.synced.is_empty() { l.plain.clone() } else { l.synced.iter().map(|(_, s)| s.clone()).collect() };
        self.translation = Some((key.clone(), None));
        let lang = crate::lyrics::LANGS[key.1.min(crate::lyrics::LANGS.len() - 1)].0;
        let tx = self.jobs_tx.clone();
        std::thread::spawn(move || {
            let result = crate::lyrics::translate(&lines, lang);
            let _ = tx.send(Job::Translation { key, result });
        });
    }

    /// The translation of line `i` of the current lyrics, if shown.
    pub fn translated(&self, i: usize) -> Option<&str> {
        if !self.store.prefs.lyrics_translate {
            return None;
        }
        let ((p, _), Some(lines)) = self.translation.as_ref()? else { return None };
        let (k, _) = self.lyrics.as_ref()?;
        (p == k).then(|| lines.get(i).map(String::as_str)).flatten().filter(|s| !s.is_empty())
    }

    fn fetch_lyrics(&mut self, song: usize) {
        let t = &self.songs[song];
        if !self.store.prefs.lyrics_online {
            self.lyrics = Some((t.path.clone(), LyricsState::Failed("Online lyrics lookup is off in Settings.".into())));
            return;
        }
        self.lyrics = Some((t.path.clone(), LyricsState::Loading));
        let tx = self.jobs_tx.clone();
        let duration = t.duration.map(|d| d.as_secs_f32());
        let (artist, title, key) = (t.artist.clone(), t.title.clone(), t.path.clone());
        std::thread::spawn(move || {
            let result = crate::lyrics::fetch(&artist, &title, duration);
            let _ = tx.send(Job::Lyrics { key, result });
        });
    }

    fn on_track_start(&mut self, song: usize) {
        let t = self.songs[song].clone();
        self.listen = Some(Listen { song, started: now_unix(), seconds: 0.0, scrobbled: false });
        self.last_presence = None;
        // Lyrics are fetched for every song so the lyrics view opens instantly.
        self.fetch_lyrics(song);
        if let Some(c) = self.lastfm_creds() {
            let tx = self.jobs_tx.clone();
            std::thread::spawn(move || {
                let r = crate::lastfm::now_playing(&c, &t.artist, &t.title, &t.album, t.duration.map(|d| d.as_secs_f32()));
                let _ = tx.send(Job::Lastfm(r));
            });
        }
    }

    fn lastfm_creds(&self) -> Option<crate::lastfm::Creds> {
        let l = &self.store.lastfm;
        (l.enabled && !l.session.is_empty() && !l.api_key.is_empty()).then(|| crate::lastfm::Creds {
            api_key: l.api_key.clone(),
            secret: l.secret.clone(),
            session: l.session.clone(),
        })
    }

    /// Counts listening time and scrobbles after half the song (or 4 minutes).
    fn track_listening(&mut self, dt: f32) {
        let playing = self.is_playing();
        let creds = self.lastfm_creds();
        let Some(l) = &mut self.listen else { return };
        if playing {
            l.seconds += dt;
        }
        let t = &self.songs[l.song];
        let dur = t.duration.map(|d| d.as_secs_f32()).unwrap_or(0.0);
        if l.scrobbled || dur < 30.0 || l.seconds < (dur / 2.0).min(240.0) {
            return;
        }
        l.scrobbled = true;
        if let Some(c) = creds {
            let (t, started, tx) = (t.clone(), l.started, self.jobs_tx.clone());
            std::thread::spawn(move || {
                let r = crate::lastfm::scrobble(&c, &t.artist, &t.title, &t.album, t.duration.map(|d| d.as_secs_f32()), started);
                let _ = tx.send(Job::Lastfm(r));
            });
        }
    }

    fn update_discord(&mut self, now: f64) {
        let Some(tx) = &self.discord else { return };
        let presence = if self.is_playing() {
            self.current_track().map(|t| {
                let rate = self.store.fx.rate();
                let start = now_unix() - (self.position() / rate) as i64;
                discord::Presence {
                    title: t.title.clone(),
                    artist: if self.store.prefs.discord_artist { t.artist.clone() } else { String::new() },
                    album: t.album.clone(),
                    image: t.remote.as_ref().and_then(|r| r.thumb.clone()),
                    start: Some(start),
                    end: t.duration.map(|d| start + (d.as_secs_f32() / rate) as i64),
                }
            })
        } else {
            None
        };
        let changed = match &self.last_presence {
            None => true,
            Some((old, _)) => match (old, &presence) {
                (Some(a), Some(b)) => a.title != b.title || a.start.zip(b.start).is_some_and(|(x, y)| (x - y).abs() > 2),
                (None, None) => false,
                _ => true,
            },
        };
        if changed {
            let _ = tx.send(discord::Msg::Set(presence.clone()));
            self.last_presence = Some((presence, now));
        }
    }

    pub fn set_discord(&mut self, on: bool) {
        self.store.discord = on;
        match (on, &self.discord) {
            (true, None) => self.discord = Some(discord::spawn(self.store.discord_client_id.clone())),
            (false, Some(tx)) => {
                let _ = tx.send(discord::Msg::Set(None));
                self.discord = None;
            }
            _ => {}
        }
        self.last_presence = None;
        self.save();
    }

    pub fn set_discord_client(&mut self) {
        if let Some(tx) = &self.discord {
            let _ = tx.send(discord::Msg::ClientId(self.store.discord_client_id.clone()));
        }
        self.last_presence = None;
        self.save();
    }

    fn random_pos(&mut self) -> usize {
        // xorshift64: good enough for picking a song.
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        let n = self.queue.len().max(1);
        let mut i = (self.rng % n as u64) as usize;
        if n > 1 && Some(i) == self.queue_pos {
            i = (i + 1) % n;
        }
        i
    }

    fn following(&mut self) -> Option<usize> {
        let n = self.queue.len();
        if n == 0 {
            return None;
        }
        if self.shuffle {
            return Some(self.random_pos());
        }
        match self.queue_pos {
            Some(i) if i + 1 < n => Some(i + 1),
            Some(_) if self.repeat == Repeat::All => Some(0),
            Some(_) => None,
            None => Some(0),
        }
    }

    fn toggle_play(&mut self) {
        if self.pending.is_some() {
            return;
        }
        let Some(engine) = &self.engine else { return };
        match self.queue_pos {
            Some(p) if engine.is_finished() => self.play_pos(p),
            Some(_) if engine.is_paused() => engine.play(),
            Some(_) => engine.pause(),
            None => {
                // Nothing queued yet: start what the user is looking at.
                let list = self.visible_list();
                if !list.is_empty() {
                    self.queue = list;
                    let start = if self.shuffle { self.random_pos() } else { 0 };
                    self.play_pos(start);
                }
            }
        }
    }

    /// The song list of the page on screen.
    pub fn visible_list(&mut self) -> Vec<usize> {
        if !self.search.trim().is_empty() {
            return self.search_results();
        }
        match self.page.clone() {
            Page::Home | Page::Lyrics => self.home_items(),
            Page::Liked => self.liked_songs(),
            Page::Playlist(id) => self.saved_playlist(id),
            Page::Mix(i) => self.mixes.get(i).map(|m| m.songs.clone()).unwrap_or_default(),
            Page::Folder(f) => self.playlists.iter().find(|p| p.folder == f).map(|p| p.tracks.clone()).unwrap_or_default(),
        }
    }

    fn previous(&mut self) {
        let Some(pos) = self.queue_pos else { return };
        if self.position() > 3.0 {
            self.play_pos(pos);
            return;
        }
        let prev = if self.shuffle {
            self.history.pop()
        } else {
            pos.checked_sub(1).or((self.repeat == Repeat::All).then(|| self.queue.len() - 1))
        };
        match prev {
            Some(p) => {
                self.play_pos(p);
                // Going back must not push the track we left onto the history.
                if self.shuffle {
                    self.history.pop();
                }
            }
            None => self.play_pos(pos),
        }
    }

    /// Tray, global shortcuts and close-to-tray.
    fn desktop_events(&mut self, ctx: &egui::Context) {
        if self.desktop.is_none() {
            self.desktop = Some(crate::desktop::Desktop::new(ctx, self.store.prefs.global_shortcuts));
        }
        let events: Vec<_> = self.desktop.as_ref().map(|d| d.rx.try_iter().collect()).unwrap_or_default();
        for ev in events {
            use crate::desktop::DeskEvent;
            match ev {
                DeskEvent::Show => self.show_main(ctx),
                DeskEvent::PlayPause => self.actions.push(Action::TogglePlay),
                DeskEvent::Next => self.actions.push(Action::Next),
                DeskEvent::Previous => self.actions.push(Action::Previous),
                DeskEvent::Mini => {
                    self.mini = !self.mini;
                    // `ui` opens the small window, and a minimized window only gets one when it asks.
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                }
                DeskEvent::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.store.prefs.close_to_tray && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if ctx.input(|i| i.viewport().minimized == Some(true)) {
                // winit misses a window that is minimized by another program, and hiding it
                // would then leave it 160 pixels wide and off the screen. This tells winit.
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden = true;
        }
        self.trim_in_background(ctx);
    }

    /// Like Riff: trims memory 1.5 s after the window is minimized, hidden or
    /// loses focus, then every 3 minutes while it stays in the background.
    fn trim_in_background(&mut self, ctx: &egui::Context) {
        let (focused, minimized) = ctx.input_for(egui::ViewportId::ROOT, |i| (i.viewport().focused.unwrap_or(true), i.viewport().minimized.unwrap_or(false)));
        let background = self.hidden || minimized || !focused;
        let now = self.now();
        if !background {
            self.background_since = None;
            return;
        }
        let since = *self.background_since.get_or_insert(now);
        let first = self.last_trim < since && now - since >= 1.5;
        if first || now - self.last_trim >= 180.0 {
            crate::desktop::trim_memory();
            self.last_trim = now;
        } else if self.last_trim < since {
            ctx.request_repaint_after(Duration::from_millis(1600));
        }
    }

    fn auto_advance(&mut self) {
        let Some(pos) = self.queue_pos else { return };
        if self.pending.is_some() || self.error.is_some() && self.engine.as_ref().is_some_and(|e| e.is_finished()) && self.position() == 0.0 {
            return;
        }
        let ended = self.engine.as_ref().is_some_and(|e| !e.is_paused() && e.is_finished());
        if !ended {
            // With crossfade, the next song starts that many seconds before this one ends.
            let cf = self.store.prefs.crossfade;
            let playing = self.engine.as_ref().is_some_and(|e| !e.is_paused() && !e.is_fading());
            if cf > 0.05 && playing && self.repeat != Repeat::One && !self.sleep.is_some_and(|s| s.track_end) {
                let dur = self.current_track().and_then(|t| t.duration).map_or(0.0, |d| d.as_secs_f32());
                let left = dur - self.position();
                if dur > cf * 3.0 && left > 0.0 && left <= cf * self.store.fx.rate() {
                    if let Some(n) = self.following().filter(|&n| self.can_play(n)) {
                        self.play_pos(n);
                    }
                }
            }
            return;
        }
        if self.sleep.is_some_and(|s| s.track_end) {
            self.sleep = None;
            if let Some(e) = &self.engine {
                e.pause();
            }
        } else if self.repeat == Repeat::One {
            self.play_pos(pos);
        } else if let Some(n) = self.following() {
            self.play_pos(n);
        } else if let Some(e) = &self.engine {
            e.pause();
        }
    }

    fn apply_volume(&self) {
        if let Some(e) = &self.engine {
            let v = self.store.volume;
            e.set_volume(if self.muted { 0.0 } else { v * v });
        }
    }

    fn navigate(&mut self, page: Page) {
        self.search.clear();
        if self.page != page {
            let old = std::mem::replace(&mut self.page, page);
            self.back.push(old);
            self.forward.clear();
        }
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    // ---------------------------------------------------------------- actions

    fn apply(&mut self, ctx: &egui::Context) {
        for action in std::mem::take(&mut self.actions) {
            match action {
                Action::PlayList(list, pos) => {
                    self.queue = list;
                    self.queue_pos = None;
                    self.history.clear();
                    self.play_pos(pos);
                }
                Action::ShufflePlay(list) => {
                    if !list.is_empty() {
                        self.shuffle = true;
                        self.queue = list;
                        self.queue_pos = None;
                        self.history.clear();
                        let p = self.random_pos();
                        self.play_pos(p);
                    }
                }
                Action::PlayQueuePos(p) => self.play_pos(p),
                Action::TogglePlay => self.toggle_play(),
                Action::Next => {
                    if let Some(n) = self.following() {
                        self.play_pos(n);
                    }
                }
                Action::Previous => self.previous(),
                Action::ToggleShuffle => self.shuffle = !self.shuffle,
                Action::CycleRepeat => {
                    self.repeat = match self.repeat {
                        Repeat::Off => Repeat::All,
                        Repeat::All => Repeat::One,
                        Repeat::One => Repeat::Off,
                    }
                }
                Action::ToggleLike(song) => {
                    if let Some(path) = self.songs.get(song).map(|t| t.path.clone()) {
                        self.remember(song);
                        self.store.toggle_like(&path);
                        self.save();
                    }
                }
                Action::Navigate(page) => self.navigate(page),
                Action::Back => {
                    if let Some(p) = self.back.pop() {
                        let old = std::mem::replace(&mut self.page, p);
                        self.forward.push(old);
                        self.search.clear();
                    }
                }
                Action::Forward => {
                    if let Some(p) = self.forward.pop() {
                        let old = std::mem::replace(&mut self.page, p);
                        self.back.push(old);
                        self.search.clear();
                    }
                }
                Action::AddFolder => {
                    if let Some(folder) = rfd::FileDialog::new().set_title("Add a music folder").pick_folder() {
                        self.add_folder(folder, ctx);
                    }
                }
                Action::RemoveFolder(folder) => {
                    self.store.folders.retain(|f| f != &folder);
                    self.playlists.retain(|p| p.folder != folder);
                    self.save();
                    self.drop_page(&Page::Folder(folder));
                }
                Action::SetCarousel(i) => self.carousel = i,
                Action::ShowRight(view) => {
                    if self.store.right_panel && self.right_view == view {
                        self.store.right_panel = false;
                    } else {
                        self.right_view = view;
                        self.store.right_panel = true;
                    }
                    self.save();
                }
                Action::ToggleMute => {
                    self.muted = !self.muted;
                    self.apply_volume();
                }
                Action::SetVolume(v, done) => {
                    self.store.volume = v;
                    self.muted = false;
                    self.apply_volume();
                    if done {
                        self.save();
                    }
                }
                Action::Seek(secs) => {
                    self.seek_drag = None;
                    if let Some(e) = &self.engine {
                        if let Err(err) = e.seek(Duration::from_secs_f32(secs)) {
                            self.error = Some(err);
                        }
                    }
                    self.last_presence = None;
                }
                Action::RevealFile(song) => {
                    if let Some(t) = self.songs.get(song) {
                        match &t.remote {
                            Some(r) => {
                                let link = if r.url.starts_with("search:") { r.url.trim_start_matches("search:").to_string() } else { r.url.clone() };
                                ctx.copy_text(link);
                                self.toast("Link copied", ctx);
                            }
                            None => {
                                let _ = std::process::Command::new("explorer").arg("/select,").arg(&t.path).spawn();
                            }
                        }
                    }
                }
                Action::AddToQueue(song) => {
                    if self.queue_pos.is_none() {
                        self.queue = vec![song];
                        self.play_pos(0);
                    } else {
                        self.queue.push(song);
                        self.toast("Added to queue", ctx);
                    }
                }
                Action::PlayNext(song) => match self.queue_pos {
                    Some(p) => {
                        self.queue.insert(p + 1, song);
                        self.toast("Playing next", ctx);
                    }
                    None => {
                        self.queue = vec![song];
                        self.play_pos(0);
                    }
                },
                Action::RemoveFromQueue(qpos) => {
                    if Some(qpos) != self.queue_pos && qpos < self.queue.len() {
                        self.queue.remove(qpos);
                        if let Some(p) = self.queue_pos.filter(|&p| p > qpos) {
                            self.queue_pos = Some(p - 1);
                        }
                        self.history.clear();
                    }
                }
                Action::AddToPlaylist(song, id) => {
                    self.remember(song);
                    let key = self.songs[song].path.clone();
                    if let Some(p) = self.store.playlist_mut(id) {
                        if !p.tracks.contains(&key) {
                            p.tracks.push(key);
                        }
                        let name = p.name.clone();
                        self.save();
                        self.toast(format!("Added to {name}"), ctx);
                    }
                }
                Action::RemoveFromPlaylist(id, row) => {
                    if let Some(p) = self.store.playlist_mut(id) {
                        if row < p.tracks.len() {
                            p.tracks.remove(row);
                        }
                        self.save();
                    }
                }
                Action::CreatePlaylist(name, song) => {
                    let mut tracks = Vec::new();
                    if let Some(s) = song {
                        self.remember(s);
                        tracks.push(self.songs[s].path.clone());
                    }
                    let name = if name.trim().is_empty() { format!("My Playlist #{}", self.store.playlists.len() + 1) } else { name.trim().to_string() };
                    let id = self.store.new_playlist(name, tracks, None);
                    self.save();
                    self.modal = None;
                    if song.is_none() {
                        self.navigate(Page::Playlist(id));
                    } else {
                        self.toast("Playlist created", ctx);
                    }
                }
                Action::DeletePlaylist(id) => {
                    self.store.playlists.retain(|p| p.id != id);
                    self.save();
                    self.drop_page(&Page::Playlist(id));
                }
                Action::RenamePlaylist(id, name) => {
                    if let Some(p) = self.store.playlist_mut(id) {
                        if !name.trim().is_empty() {
                            p.name = name.trim().to_string();
                        }
                    }
                    self.modal = None;
                    self.save();
                }
                Action::Import(url) => {
                    if let Some(Modal::Import { busy, error, .. }) = &mut self.modal {
                        *busy = true;
                        *error = None;
                    }
                    let tx = self.jobs_tx.clone();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let result = online::import(&url);
                        let _ = tx.send(Job::Import { url, result });
                        ctx.request_repaint();
                    });
                }
                Action::OpenModal(m) => self.modal = Some(m),
                Action::CloseModal => self.modal = None,
                Action::SetFx(s, save) => {
                    if let Some(e) = &self.engine {
                        e.set_fx(&s);
                    }
                    self.store.fx = s;
                    self.last_presence = None;
                    if save {
                        self.save();
                    }
                }
                Action::SetSearchTab(tab) => self.search_tab = tab,
                Action::SearchNow => {
                    let q = self.search.trim().to_string();
                    if !q.is_empty() {
                        self.store.push_search(&q);
                        self.save();
                        self.start_search(q, ctx);
                    }
                }
                Action::ToggleLyrics => {
                    if self.page == Page::Lyrics {
                        if let Some(p) = self.back.pop() {
                            self.page = p;
                        } else {
                            self.page = Page::Home;
                        }
                    } else {
                        self.navigate(Page::Lyrics);
                    }
                }
                Action::LastfmLogin(user, password) => {
                    let (key, secret) = (self.store.lastfm.api_key.trim().to_string(), self.store.lastfm.secret.trim().to_string());
                    if key.is_empty() || secret.is_empty() {
                        self.lastfm_status = Some("Enter your API key and shared secret first.".into());
                        continue;
                    }
                    self.lastfm_busy = true;
                    self.lastfm_status = None;
                    let tx = self.jobs_tx.clone();
                    let ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let r = crate::lastfm::login(&key, &secret, &user, &password);
                        let _ = tx.send(Job::LastfmLogin(r));
                        ctx.request_repaint();
                    });
                }
                Action::LastfmLogout => {
                    self.store.lastfm.session.clear();
                    self.store.lastfm.user.clear();
                    self.lastfm_status = Some("Disconnected".into());
                    self.save();
                }
                Action::Save => self.save(),
                Action::ClearCache => {
                    stream::clear_cache();
                    self.downloads.clear();
                    self.toast("Cache cleared", ctx);
                }
                Action::CheckUpdate => self.check_update(false, ctx),
                Action::InstallUpdate(release) => {
                    self.update = updater::State::Downloading(release.clone());
                    let (tx, ctx) = (self.jobs_tx.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let result = updater::install(&release).map(|()| release.version);
                        let _ = tx.send(Job::UpdateInstalled(result));
                        ctx.request_repaint();
                    });
                }
                Action::InstallTools(list) => {
                    self.tools = tools::State::Installing(String::new());
                    let (tx, ctx) = (self.jobs_tx.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let send = |state| {
                            let _ = tx.send(Job::Tools(state));
                            ctx.request_repaint();
                        };
                        let result = tools::install(&list, |step| send(tools::State::Installing(step)));
                        send(result.map_or_else(tools::State::Failed, |()| tools::State::Idle));
                    });
                }
                Action::RestartForUpdate => {
                    self.save();
                    updater::RESTART.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.quitting = true;
                    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
                }
                Action::Toast(msg) => self.toast(msg, ctx),
                Action::CreatePlaylistFrom(name, songs) => {
                    let tracks = songs
                        .iter()
                        .map(|&s| {
                            self.remember(s);
                            self.songs[s].path.clone()
                        })
                        .collect();
                    let id = self.store.new_playlist(name, tracks, None);
                    self.save();
                    self.navigate(Page::Playlist(id));
                }
                Action::ToggleKaraoke => {
                    self.karaoke = !self.karaoke;
                    self.overlay = Overlay::None;
                }
                Action::ToggleMini => self.mini = !self.mini,
                Action::TogglePin(song) => {
                    let key = self.songs[song].path.clone();
                    if let Some(i) = self.store.pinned.iter().position(|p| *p == key) {
                        self.store.pinned.remove(i);
                    } else {
                        self.remember(song);
                        self.store.pinned.insert(0, key);
                        self.store.pinned.truncate(50);
                    }
                    self.save();
                }
                Action::RefetchLyrics => {
                    if let Some(s) = self.current() {
                        self.fetch_lyrics(s);
                    }
                }
                Action::RefreshMixes => {
                    self.mix_day = -1;
                    self.mix_checked = -10.0;
                }
                Action::ExportPlaylists => {
                    let Some(path) = rfd::FileDialog::new().set_file_name("sigil-playlists.json").add_filter("JSON", &["json"]).save_file() else { continue };
                    let keys: std::collections::HashSet<&PathBuf> = self.store.playlists.iter().flat_map(|p| &p.tracks).collect();
                    let remote: HashMap<&PathBuf, &crate::library::RemoteMeta> = self.store.remote.iter().filter(|(k, _)| keys.contains(k)).collect();
                    let json = serde_json::json!({ "playlists": self.store.playlists, "remote": remote });
                    match std::fs::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default()) {
                        Ok(()) => self.toast(format!("Exported {} playlists", self.store.playlists.len()), ctx),
                        Err(e) => self.toast(format!("Export failed: {e}"), ctx),
                    }
                }
                Action::ImportCsv => {
                    let Some(path) = rfd::FileDialog::new().add_filter("CSV", &["csv"]).pick_file() else { continue };
                    let name = path.file_stem().map(|s| s.to_string_lossy().replace('_', " ")).unwrap_or_default();
                    let result = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| online::import_csv(&name, &t));
                    let _ = self.jobs_tx.send(Job::Import { url: String::new(), result });
                    ctx.request_repaint();
                }
                Action::ImportPlaylists => {
                    let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() else { continue };
                    #[derive(serde::Deserialize)]
                    struct Export {
                        playlists: Vec<crate::store::SavedPlaylist>,
                        #[serde(default)]
                        remote: HashMap<PathBuf, crate::library::RemoteMeta>,
                    }
                    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Export>(&t).map_err(|e| e.to_string())) {
                        Ok(ex) => {
                            let n = ex.playlists.len();
                            self.store.remote.extend(ex.remote);
                            for p in ex.playlists {
                                self.store.new_playlist(p.name, p.tracks, p.source_url);
                            }
                            self.save();
                            self.toast(format!("Imported {n} playlists"), ctx);
                        }
                        Err(e) => self.toast(format!("Import failed: {e}"), ctx),
                    }
                }
            }
        }
    }

    /// Leaves a page that no longer exists.
    fn drop_page(&mut self, page: &Page) {
        self.back.retain(|p| p != page);
        self.forward.retain(|p| p != page);
        if &self.page == page {
            self.page = Page::Home;
        }
    }

    // ------------------------------------------------------------------ frame

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let typing = ctx.memory(|m| m.focused().is_some());
        if self.modal.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.actions.push(Action::CloseModal);
            }
            return;
        }
        if self.karaoke && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.actions.push(Action::ToggleKaraoke);
            return;
        }
        if !typing && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.actions.push(Action::TogglePlay);
        }
        if self.overlay != Overlay::None {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.overlay = Overlay::None;
                ctx.memory_mut(|m| m.request_focus(Id::NULL));
            }
            if self.overlay == Overlay::Search {
                return;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.search.clear();
            ctx.memory_mut(|m| m.request_focus(Id::NULL));
        }
        if ctx.input(|i| i.modifiers.alt && i.key_pressed(Key::ArrowLeft)) {
            self.actions.push(Action::Back);
        }
        if ctx.input(|i| i.modifiers.alt && i.key_pressed(Key::ArrowRight)) {
            self.actions.push(Action::Forward);
        }
        if !typing && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::ArrowRight)) {
            self.actions.push(Action::Next);
        }
        if !typing && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::ArrowLeft)) {
            self.actions.push(Action::Previous);
        }
    }

    fn handle_window_resize(&self, ctx: &egui::Context, full: Rect) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let (l, r) = (p.x - full.left() < RESIZE_EDGE, full.right() - p.x < RESIZE_EDGE);
        let (t, b) = (p.y - full.top() < RESIZE_EDGE, full.bottom() - p.y < RESIZE_EDGE);
        use egui::{CursorIcon as C, ResizeDirection as D};
        let dir = match (l, r, t, b) {
            (true, _, true, _) => D::NorthWest,
            (_, true, true, _) => D::NorthEast,
            (true, _, _, true) => D::SouthWest,
            (_, true, _, true) => D::SouthEast,
            (true, ..) => D::West,
            (_, true, ..) => D::East,
            (_, _, true, _) => D::North,
            (_, _, _, true) => D::South,
            _ => return,
        };
        ctx.set_cursor_icon(match dir {
            D::West | D::East => C::ResizeHorizontal,
            D::North | D::South => C::ResizeVertical,
            D::NorthWest | D::SouthEast => C::ResizeNwSe,
            D::NorthEast | D::SouthWest => C::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
        }
    }

    /// Smoothed spectrum for the visualizer.
    fn update_spectrum(&mut self) {
        let n = self.spectrum.len();
        let fresh = match (&self.engine, self.is_playing()) {
            (Some(e), true) => e.vis.spectrum(n),
            _ => vec![0.0; n],
        };
        for (s, f) in self.spectrum.iter_mut().zip(fresh) {
            *s = if f > *s { *s + (f - *s) * 0.6 } else { *s * 0.85 + f * 0.15 };
        }
    }

    pub fn level(&self) -> f32 {
        self.spectrum.iter().take(8).sum::<f32>() / 8.0
    }
}

impl eframe::App for SigilApp {
    /// Everything that must go on when nobody is looking. eframe calls this before every `ui`,
    /// and on its own while the window is minimized. Time and key presses from egui don't belong
    /// here: without `ui` they stay those of the last frame that was drawn.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = self.now();
        let dt = (now - self.last_time).clamp(0.0, 0.5) as f32;
        self.last_time = now;
        self.poll_scans();
        self.poll_jobs(ctx);
        self.poll_pending();
        if let Some(e) = &self.engine {
            e.tick();
            if e.is_fading() {
                ctx.request_repaint_after(Duration::from_millis(30));
            }
        }
        self.auto_advance();
        self.track_listening(dt);
        self.update_discord(now);
        self.update_mixes(ctx, now);
        self.update_autoplay(ctx);
        self.desktop_events(ctx);
        if let Some(sl) = self.sleep {
            if !sl.track_end && now >= sl.until {
                self.sleep = None;
                if let Some(e) = &self.engine {
                    e.pause();
                }
            }
        }
        self.apply(ctx);

        if self.sleep.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.is_playing() || self.is_loading() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_keys(&ctx);
        self.update_search(&ctx);
        self.update_spectrum();
        self.update_translation();
        self.mini_player(&ctx);

        let full = ui.max_rect();
        let bg = crate::theme::base().unwrap_or(if self.store.dark_bg { crate::theme::BG } else { Color32::BLACK });
        ui.painter().rect_filled(full, 0, bg);
        self.paint_background(ui, full);
        self.handle_window_resize(&ctx, full);

        let bottom = Rect::from_min_max(pos2(full.left(), full.bottom() - BOTTOM_BAR_H), full.max);
        let left = Rect::from_min_max(full.min + egui::vec2(GAP, GAP), pos2(full.left() + GAP + LEFT_W, bottom.top() - GAP));
        let top = Rect::from_min_max(pos2(left.right() + GAP, full.top()), pos2(full.right(), full.top() + TOP_BAR_H + GAP));
        let right = self.store.right_panel.then(|| {
            Rect::from_min_max(pos2(full.right() - GAP - RIGHT_W, top.bottom()), pos2(full.right() - GAP, bottom.top() - GAP))
        });
        let center_right = right.map_or(full.right() - GAP, |r| r.left() - GAP);
        let center = Rect::from_min_max(pos2(left.right() + GAP, top.bottom()), pos2(center_right, bottom.top() - GAP));

        self.audio_toggles.clear();
        if self.karaoke {
            self.karaoke_ui(ui, full);
            self.apply(&ctx);
            ctx.request_repaint_after(Duration::from_millis(33));
            return;
        }
        let blocked = self.modal.is_some();
        if blocked {
            ui.disable();
        }
        self.top_bar(ui, top);
        self.left_panel(ui, left);
        self.center(ui, center);
        if let Some(r) = right {
            self.right_panel(ui, r);
        }
        self.bottom_bar(ui, bottom);
        if !blocked {
            self.overlay_ui(&ctx, full);
        }
        self.toast_ui(ui, center);
        if blocked {
            self.modal_ui(&ctx, full);
        }

        self.apply(&ctx);

        let prefs = &self.store.prefs;
        ctx.global_style_mut(|s| s.animation_time = if prefs.reduce_motion { 0.0 } else { 1.0 / 12.0 });
        if (ctx.zoom_factor() - prefs.ui_scale).abs() > 0.001 {
            ctx.set_zoom_factor(prefs.ui_scale);
        }
        if prefs.no_hand_cursor {
            ctx.output_mut(|o| {
                if o.cursor_icon == egui::CursorIcon::PointingHand {
                    o.cursor_icon = egui::CursorIcon::Default;
                }
            });
        }

        let scanning = self.playlists.iter().any(|p| p.scanning);
        let busy = self.is_loading() || self.online.values().any(|s| matches!(s, SearchState::Loading)) || self.toast.is_some();
        if self.is_playing() {
            ctx.request_repaint_after(Duration::from_millis(if self.store.visualizer { 33 } else { 66 }));
        } else if scanning || busy || self.spectrum.iter().any(|s| *s > 0.01) {
            ctx.request_repaint_after(Duration::from_millis(66));
        }
    }
}

/// First artist of a credit like "A & B", "A, B" or "A feat. B".
pub fn main_artist(artist: &str) -> String {
    let mut a = artist.trim();
    for sep in [" & ", ", ", " feat", " ft.", " x ", " X ", " with "] {
        if let Some(i) = a.find(sep) {
            a = &a[..i];
        }
    }
    a.trim().to_string()
}
