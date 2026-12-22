//! In-app updates from GitHub Releases: check, download, verify, swap Sigil.exe.
//!
//! Every release (tag `v1.2.3`) carries `Sigil.exe` and `latest.json`, both made by release.ps1.
//! The app reads `latest.json` from the newest release instead of asking api.github.com,
//! which allows only 60 requests an hour per IP address.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// GitHub repository the releases come from. It has to be public.
const REPO: &str = "paulgoated/sigil";
const MAX_SIZE: u64 = 300 * 1024 * 1024;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Bytes of the running download so far.
pub static DOWNLOADED: AtomicU64 = AtomicU64::new(0);
/// Set when the app should start again (as the new version) after its window closed.
pub static RESTART: AtomicBool = AtomicBool::new(false);

/// The contents of `latest.json`.
#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub size: u64,
    sha256: String,
}

pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    /// The new version is in place and runs after a restart.
    Installed(String),
    Failed(String),
}

fn parse_version(s: &str) -> Option<[u64; 3]> {
    let mut parts = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u64>().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

/// The newest release when it is newer than this build.
pub fn check() -> Result<Option<Release>, String> {
    let url = format!("https://github.com/{REPO}/releases/latest/download/latest.json");
    let text = crate::net::get_text(&url).map_err(|e| {
        if e.contains("404") { "No release has been published yet.".to_string() } else { e }
    })?;
    newer_release(&text, VERSION)
}

fn newer_release(manifest: &str, current: &str) -> Result<Option<Release>, String> {
    let release: Release = serde_json::from_str(manifest).map_err(|e| format!("latest.json: {e}"))?;
    let latest = parse_version(&release.version).ok_or_else(|| format!("\"{}\" is not a version like 1.2.3.", release.version))?;
    Ok((Some(latest) > parse_version(current)).then_some(release))
}

/// Downloads the release and puts it in place of the running exe.
pub fn install(release: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = exe.with_extension("update");
    let result = download(&format!("https://github.com/{REPO}/releases/download/v{}/Sigil.exe", release.version), &release.sha256, &new).and_then(|()| swap(&exe, &new));
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

fn download(url: &str, sha256: &str, to: &Path) -> Result<(), String> {
    DOWNLOADED.store(0, Ordering::Relaxed);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(30 * 60)))
        .build()
        .into();
    let mut resp = agent.get(url).header("User-Agent", "sigil").call().map_err(|e| e.to_string())?;
    let mut body = resp.body_mut().with_config().limit(MAX_SIZE).reader();
    let mut file = std::fs::File::create(to).map_err(|e| format!("Cannot write next to Sigil.exe: {e}"))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        let n = body.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        DOWNLOADED.fetch_add(n as u64, Ordering::Relaxed);
    }
    file.sync_all().map_err(|e| e.to_string())?;
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !got.eq_ignore_ascii_case(sha256) {
        return Err("The download is damaged (checksum does not match). Try again.".into());
    }
    Ok(())
}

fn old_exe(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}

/// Windows lets a running exe be renamed but not overwritten, so the old one steps aside.
fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = old_exe(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("Cannot replace Sigil.exe: {e}"))?;
    if let Err(e) = std::fs::rename(new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(format!("Cannot replace Sigil.exe: {e}"));
    }
    Ok(())
}

/// Removes the previous version left behind by an update.
pub fn clean_up() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_exe(&exe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_only_newer_versions() {
        let r = |v: &str| newer_release(&format!(r#"{{"version":"{v}","size":5,"sha256":"ab"}}"#), "0.9.1");
        assert_eq!(r("0.10.0").unwrap().unwrap().version, "0.10.0");
        assert!(r("0.9.1").unwrap().is_none());
        assert!(r("0.9.0").unwrap().is_none());
        assert!(r("nightly").is_err());
        assert!(r("../../evil").is_err());
        assert!(newer_release(r#"{"version":"1.0.0","size":5}"#, "0.9.1").is_err());
    }

    #[test]
    fn swap_replaces_and_rolls_back() {
        let dir = std::env::temp_dir().join(format!("sigil-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (exe, new) = (dir.join("Sigil.exe"), dir.join("Sigil.update"));
        std::fs::write(&exe, "one").unwrap();
        assert!(swap(&exe, &new).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"one");
        std::fs::write(&new, "two").unwrap();
        swap(&exe, &new).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"two");
        assert_eq!(std::fs::read(old_exe(&exe)).unwrap(), b"one");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Real download through GitHub's redirect, with a small public file. Run with `--ignored`.
    #[test]
    #[ignore]
    fn live_download_is_verified() {
        let base = "https://github.com/jqlang/jq/releases/download/jq-1.8.2";
        let sums = crate::net::get_text(&format!("{base}/sha256sum.txt")).unwrap();
        let sum = sums.lines().find(|l| l.ends_with("jq-windows-amd64.exe")).unwrap().split_whitespace().next().unwrap();
        let to = std::env::temp_dir().join(format!("sigil-dl-{}", std::process::id()));
        download(&format!("{base}/jq-windows-amd64.exe"), sum, &to).unwrap();
        assert_eq!(std::fs::metadata(&to).unwrap().len(), DOWNLOADED.load(Ordering::Relaxed));
        assert!(download(&format!("{base}/jq-windows-amd64.exe"), "00", &to).unwrap_err().contains("checksum"));
        std::fs::remove_file(&to).unwrap();
    }
}
