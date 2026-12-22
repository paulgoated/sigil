//! Streaming: yt-dlp downloads the audio into a cache file while ffmpeg decodes it.
//!
//! YouTube refuses direct reads of its media URLs from ffmpeg, so yt-dlp does the
//! download (`-o -`) and ffmpeg reads the growing cache file. Seeking restarts
//! ffmpeg at the new position; a finished download is replayed from the cache.

use std::fs::File;
use std::io::{Read, Write};
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::Source;
use rodio::source::SeekError;

use crate::net;

pub const RATE: u32 = 44_100;
const CHANNELS: u16 = 2;
/// Bytes downloaded before playback starts.
const START_BYTES: u64 = 96 * 1024;
/// Cache size limit in MB and stream quality (see `Prefs::quality`), set from settings.
pub static CACHE_MB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(600);
pub static QUALITY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[derive(Default)]
pub struct DlState {
    pub written: AtomicU64,
    pub done: AtomicBool,
    pub failed: Mutex<Option<String>>,
    cancel: AtomicBool,
}

impl DlState {
    pub fn ready(&self) -> bool {
        self.done.load(Ordering::Acquire) || self.written.load(Ordering::Acquire) >= START_BYTES
    }

    pub fn error(&self) -> Option<String> {
        self.failed.lock().ok().and_then(|e| e.clone())
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }
}

pub struct Download {
    pub file: PathBuf,
    pub state: Arc<DlState>,
}

/// Audio cache: a `cache` folder next to Sigil.exe, so the app and its cache live on
/// the same drive; %LOCALAPPDATA%\sigil\cache when that folder cannot be made.
pub fn cache_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("cache")));
        if let Some(dir) = beside.filter(|d| std::fs::create_dir_all(d).is_ok()) {
            return dir;
        }
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join("sigil").join("cache")
    })
    .clone()
}

fn cache_file(key: &Path) -> PathBuf {
    let name: String = key
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    cache_dir().join(format!("{name}.audio"))
}

/// Starts (or reuses) the download of a streamed song.
/// `fallback` is tried when the first URL gives nothing (e.g. DRM on SoundCloud).
pub fn download(key: &Path, url: String, fallback: Option<String>) -> Download {
    let file = cache_file(key);
    let state = Arc::new(DlState::default());
    if let Ok(meta) = std::fs::metadata(&file) {
        if meta.len() > 0 {
            state.written.store(meta.len(), Ordering::Release);
            state.done.store(true, Ordering::Release);
            // Touch so the cache cleanup keeps recently played songs.
            let _ = File::options().append(true).open(&file).and_then(|f| f.set_modified(std::time::SystemTime::now()));
            return Download { file, state };
        }
    }
    let _ = std::fs::create_dir_all(cache_dir());
    let st = state.clone();
    let target = file.clone();
    std::thread::spawn(move || {
        let part = target.with_extension("part");
        // SoundCloud songs come in pieces, which yt-dlp keeps in its current folder under the
        // same names for every song. Two downloads in one folder would mix them up.
        let pieces = target.with_extension("pieces");
        let _ = std::fs::create_dir_all(&pieces);
        let mut result = fetch(&url, &part, &pieces, &st);
        if result.is_err() && st.written.load(Ordering::Acquire) == 0 && !st.cancel.load(Ordering::Acquire) {
            if let Some(fb) = fallback {
                result = fetch(&fb, &part, &pieces, &st);
            }
        }
        let _ = std::fs::remove_dir_all(&pieces);
        match result {
            Ok(()) => {
                let _ = std::fs::rename(&part, &target);
                st.done.store(true, Ordering::Release);
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                if let Ok(mut f) = st.failed.lock() {
                    *f = Some(e);
                }
                st.done.store(true, Ordering::Release);
            }
        }
    });
    // The reader follows the part file until the download ends.
    Download { file: file.with_extension("part"), state }
}

fn quality_format() -> &'static str {
    match QUALITY.load(std::sync::atomic::Ordering::Relaxed) {
        1 => "bestaudio[abr<=160]/bestaudio/best",
        2 => "worstaudio[abr>=48]/worstaudio/bestaudio/best",
        _ => "bestaudio/best",
    }
}

fn fetch(url: &str, part: &Path, pieces: &Path, st: &DlState) -> Result<(), String> {
    let url = crate::online::resolve(url)?;
    let mut child = net::yt_dlp()?
        .args(["-q", "-f", quality_format(), "-o", "-", &url])
        .current_dir(pieces)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("yt-dlp: {e}"))?;
    let mut out = File::create(part).map_err(|e| e.to_string())?;
    let mut stdout = child.stdout.take().ok_or("yt-dlp gave no output")?;
    let mut stderr = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(e) = stderr.as_mut() {
            let _ = e.read_to_end(&mut buf);
        }
        buf
    });
    let mut buf = vec![0u8; 64 * 1024];
    st.written.store(0, Ordering::Release);
    loop {
        if st.cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            return Err("cancelled".into());
        }
        let n = stdout.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
        st.written.fetch_add(n as u64, Ordering::AcqRel);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let stderr = err_thread.join().unwrap_or_default();
    if !status.success() || st.written.load(Ordering::Acquire) == 0 {
        return Err(net::last_error_line(&stderr));
    }
    Ok(())
}

/// Deletes the oldest cached songs once the cache is over its size limit.
pub fn trim_cache() {
    let Ok(entries) = std::fs::read_dir(cache_dir()) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by_key(|f| f.0);
    for (_, len, path) in files {
        if total <= CACHE_MB.load(std::sync::atomic::Ordering::Relaxed) as u64 * 1024 * 1024 {
            break;
        }
        if path.extension().is_some_and(|e| e == "audio") && std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

pub fn cache_size() -> u64 {
    std::fs::read_dir(cache_dir())
        .map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum())
        .unwrap_or(0)
}

pub fn clear_cache() {
    if let Ok(d) = std::fs::read_dir(cache_dir()) {
        for e in d.flatten() {
            if e.path().extension().is_some_and(|x| x == "audio") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

// ------------------------------------------------------------------ source

/// Decoded PCM from ffmpeg, as a rodio source.
pub struct PcmStream {
    file: PathBuf,
    final_file: PathBuf,
    state: Arc<DlState>,
    total: Option<Duration>,
    rx: Receiver<Vec<f32>>,
    buf: Vec<f32>,
    pos: usize,
    child: Option<Child>,
    stop: Arc<AtomicBool>,
}

impl PcmStream {
    pub fn new(dl: &Download, total: Option<Duration>) -> Result<Self, String> {
        let (_, rx) = sync_channel(1);
        let final_file = dl.file.with_extension("audio");
        let mut s = Self {
            file: dl.file.clone(),
            final_file,
            state: dl.state.clone(),
            total,
            rx,
            buf: Vec::new(),
            pos: 0,
            child: None,
            stop: Arc::new(AtomicBool::new(false)),
        };
        s.start(Duration::ZERO)?;
        Ok(s)
    }

    fn start(&mut self, at: Duration) -> Result<(), String> {
        self.kill();
        let ffmpeg = net::tools().ffmpeg.as_ref().ok_or("ffmpeg not found. Install it (scoop install ffmpeg).")?;
        let done = self.state.done.load(Ordering::Acquire) && self.state.error().is_none();
        // A finished download is read straight from the cache, so ffmpeg can seek in it.
        let input = if done && self.final_file.is_file() { Some(self.final_file.clone()) } else { None };

        let mut cmd = net::command(ffmpeg);
        cmd.args(["-v", "error"]);
        if at > Duration::ZERO {
            cmd.args(["-ss", &format!("{:.3}", at.as_secs_f64())]);
        }
        match &input {
            Some(f) => {
                cmd.arg("-nostdin").arg("-i").arg(f).stdin(Stdio::null());
            }
            None => {
                cmd.args(["-i", "pipe:0"]).stdin(Stdio::piped());
            }
        }
        cmd.args(["-vn", "-f", "f32le", "-ac", "2", "-ar", &RATE.to_string(), "pipe:1"]);
        cmd.stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| format!("ffmpeg: {e}"))?;

        let stop = Arc::new(AtomicBool::new(false));
        if input.is_none() {
            let mut stdin = child.stdin.take().ok_or("ffmpeg stdin")?;
            let (file, final_file, state, stop) = (self.file.clone(), self.final_file.clone(), self.state.clone(), stop.clone());
            std::thread::spawn(move || follow(&file, &final_file, &state, &stop, &mut stdin));
        }
        let mut stdout = child.stdout.take().ok_or("ffmpeg stdout")?;
        let (tx, rx) = sync_channel::<Vec<f32>>(48);
        let st = stop.clone();
        std::thread::spawn(move || read_pcm(&mut stdout, &tx, &st));

        self.child = Some(child);
        self.stop = stop;
        self.rx = rx;
        self.buf.clear();
        self.pos = 0;
        Ok(())
    }

    fn kill(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for PcmStream {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Feeds the growing download to ffmpeg, waiting for more bytes until it is complete.
fn follow(part: &Path, final_file: &Path, state: &DlState, stop: &AtomicBool, out: &mut impl Write) {
    let mut f = match File::open(part).or_else(|_| File::open(final_file)) {
        Ok(f) => f,
        Err(_) => return,
    };
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        match f.read(&mut buf) {
            Ok(0) => {
                if state.done.load(Ordering::Acquire) {
                    // The part file may have been renamed; the handle still reads it to the end.
                    if let Ok(n) = f.read(&mut buf) {
                        if n > 0 {
                            let _ = out.write_all(&buf[..n]);
                            continue;
                        }
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            Ok(n) => {
                if out.write_all(&buf[..n]).is_err() {
                    return;
                }
            }
            Err(_) => return,
        }
    }
}

fn read_pcm(stdout: &mut impl Read, tx: &SyncSender<Vec<f32>>, stop: &AtomicBool) {
    let mut raw = vec![0u8; 16 * 1024];
    let mut carry: Vec<u8> = Vec::new();
    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        let n = match stdout.read(&mut raw) {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        carry.extend_from_slice(&raw[..n]);
        let whole = carry.len() / 4 * 4;
        let samples: Vec<f32> = carry[..whole].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        carry.drain(..whole);
        if tx.send(samples).is_err() {
            return;
        }
    }
}

impl Iterator for PcmStream {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        loop {
            if self.pos < self.buf.len() {
                let s = self.buf[self.pos];
                self.pos += 1;
                return Some(s);
            }
            match self.rx.try_recv() {
                Ok(chunk) => {
                    self.buf = chunk;
                    self.pos = 0;
                }
                // Still downloading or decoding: play silence instead of ending.
                Err(TryRecvError::Empty) => return Some(0.0),
                Err(TryRecvError::Disconnected) => return None,
            }
        }
    }
}

impl Source for PcmStream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> rodio::ChannelCount {
        NonZero::new(CHANNELS).unwrap()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        NonZero::new(RATE).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.total
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.start(pos).map_err(|e| SeekError::Other(Arc::new(std::io::Error::other(e))))
    }
}
