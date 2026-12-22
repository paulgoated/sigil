//! HTTP helpers and the external tools (yt-dlp, ffmpeg) Sigil streams with.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use sha2::{Digest, Sha256};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .into()
    })
}

pub fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    agent()
        .get(url)
        .header("User-Agent", UA)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(20 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

pub fn get_text(url: &str) -> Result<String, String> {
    let bytes = get_bytes(url)?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

pub fn get_json(url: &str) -> Result<serde_json::Value, String> {
    serde_json::from_str(&get_text(url)?).map_err(|e| e.to_string())
}

pub fn post_json(url: &str, headers: &[(&str, &str)], body: &serde_json::Value) -> Result<serde_json::Value, String> {
    let mut req = agent().post(url).header("User-Agent", UA).header("Content-Type", "application/json");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let text = req
        .send(body.to_string())
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn post_form(url: &str, form: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let resp = agent()
        .post(url)
        .header("User-Agent", "sigil")
        .config()
        .http_status_as_error(false)
        .build()
        .send_form(form.iter().copied())
        .map_err(|e| e.to_string())?;
    let text = resp.into_body().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Percent-encodes a query parameter value.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

// --------------------------------------------------------------- downloads

/// How far a download is.
pub struct Progress {
    done: AtomicU64,
    /// 0 while the size is not known.
    total: AtomicU64,
}

impl Progress {
    pub const fn new() -> Self {
        Self { done: AtomicU64::new(0), total: AtomicU64::new(0) }
    }

    pub fn start(&self, total: u64) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
    }

    pub fn percent(&self) -> Option<u64> {
        (self.done.load(Ordering::Relaxed) * 100).checked_div(self.total.load(Ordering::Relaxed))
    }
}

/// Downloads a file over HTTPS and checks its SHA-256. The caller removes `to` after an error.
pub fn download(url: &str, sha256: &str, to: &Path, progress: &Progress) -> Result<(), String> {
    const MAX_SIZE: u64 = 300 * 1024 * 1024;
    progress.start(0);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(30 * 60)))
        .build()
        .into();
    let mut resp = agent.get(url).header("User-Agent", "sigil").call().map_err(|e| e.to_string())?;
    progress.start(resp.body().content_length().unwrap_or(0));
    let mut body = resp.body_mut().with_config().limit(MAX_SIZE).reader();
    let mut file = std::fs::File::create(to).map_err(|e| format!("Cannot write {}: {e}", to.display()))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        let n = body.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        progress.done.fetch_add(n as u64, Ordering::Relaxed);
    }
    file.sync_all().map_err(|e| e.to_string())?;
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !got.eq_ignore_ascii_case(sha256) {
        return Err("The download is damaged (checksum does not match). Try again.".into());
    }
    Ok(())
}

// ------------------------------------------------------------------ tools

/// Where a folder of Sigil's own can be: next to Sigil.exe, so the app and its files live on
/// the same drive, or in %LOCALAPPDATA%\sigil when that place cannot be written.
pub fn own_places(name: &str) -> Vec<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(name)));
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("sigil").join(name);
    beside.into_iter().chain([local]).collect()
}

/// Makes a folder of Sigil's own in the first place that allows it.
pub fn own_dir(name: &str) -> PathBuf {
    let mut places = own_places(name);
    let i = places.iter().position(|d| std::fs::create_dir_all(d).is_ok()).unwrap_or(places.len() - 1);
    places.swap_remove(i)
}

/// The error of everything that cannot work without yt-dlp and ffmpeg.
pub const TOOLS_MISSING: &str = "This needs yt-dlp and ffmpeg. Download them in Settings, Storage.";

/// The programs Sigil streams with, where they were found.
pub struct Tools {
    pub yt_dlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    /// yt-dlp needs a JavaScript runtime for YouTube.
    pub node: Option<PathBuf>,
}

impl Tools {
    pub fn can_stream(&self) -> bool {
        self.yt_dlp.is_some() && self.ffmpeg.is_some()
    }
}

static TOOLS: Mutex<Option<Arc<Tools>>> = Mutex::new(None);

pub fn tools() -> Arc<Tools> {
    let known = TOOLS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    known.unwrap_or_else(find_tools)
}

/// Looks for the tools again, such as after a download.
pub fn find_tools() -> Arc<Tools> {
    let t = Arc::new(Tools { yt_dlp: find("yt-dlp"), ffmpeg: find("ffmpeg"), node: find("node") });
    *TOOLS.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.clone());
    t
}

/// Looks next to Sigil.exe, then in its `tools` folder (see tools.rs), then on PATH.
fn find(name: &str) -> Option<PathBuf> {
    let exe = format!("{name}.exe");
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let own = own_places("tools").into_iter().map(|d| d.join(name));
    let path_dirs = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    beside.into_iter().chain(own).chain(path_dirs).map(|d| d.join(&exe)).find(|p| p.is_file())
}

/// A command that never opens a console window (the release build has none).
pub fn command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// yt-dlp with the flags every call shares.
pub fn yt_dlp() -> Result<Command, String> {
    let tools = tools();
    let mut cmd = command(tools.yt_dlp.as_ref().ok_or(TOOLS_MISSING)?);
    cmd.args(["--no-warnings", "--no-playlist"]);
    if let Some(node) = &tools.node {
        let mut runtime = std::ffi::OsString::from("node:");
        runtime.push(node);
        cmd.arg("--js-runtimes").arg(runtime);
    }
    Ok(cmd)
}

/// Runs yt-dlp and parses its JSON output.
pub fn yt_dlp_json(args: &[&str]) -> Result<serde_json::Value, String> {
    let out = yt_dlp()?
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("yt-dlp: {e}"))?;
    if !out.status.success() {
        return Err(last_error_line(&out.stderr));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("yt-dlp output: {e}"))
}

/// The most useful line of a tool's stderr, for error messages.
pub fn last_error_line(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    text.lines()
        .rev()
        .find(|l| l.contains("ERROR"))
        .or_else(|| text.lines().rev().find(|l| !l.trim().is_empty()))
        .map(|l| l.trim().trim_start_matches("ERROR:").trim().to_string())
        .unwrap_or_else(|| "unknown error".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real download through GitHub's redirect, with a small public file. Run with `--ignored`.
    #[test]
    #[ignore]
    fn live_download_is_verified() {
        let base = "https://github.com/jqlang/jq/releases/download/jq-1.8.2";
        let sums = get_text(&format!("{base}/sha256sum.txt")).unwrap();
        let sum = sums.lines().find(|l| l.ends_with("jq-windows-amd64.exe")).unwrap().split_whitespace().next().unwrap();
        let to = std::env::temp_dir().join(format!("sigil-dl-{}", std::process::id()));
        let progress = Progress::new();
        assert_eq!(progress.percent(), None);
        download(&format!("{base}/jq-windows-amd64.exe"), sum, &to, &progress).unwrap();
        assert_eq!(progress.percent(), Some(100));
        assert!(download(&format!("{base}/jq-windows-amd64.exe"), "00", &to, &progress).unwrap_err().contains("checksum"));
        std::fs::remove_file(&to).unwrap();
    }
}
