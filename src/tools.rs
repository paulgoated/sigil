//! Downloads the programs Sigil streams with, for people who do not have them yet.
//!
//! Each program gets a folder of its own in Sigil's `tools` folder: `tools\yt-dlp\yt-dlp.exe`.
//! `net::tools` looks there before it looks on PATH.

use std::fs::File;
use std::path::Path;
use std::time::Duration;

use crate::net;

pub struct Tool {
    /// Also the name of its folder and exe.
    pub name: &'static str,
    url: &'static str,
    checksum: Checksum,
    pack: Pack,
    version_arg: &'static str,
    /// Size of the download.
    mb: u32,
}

enum Checksum {
    Sha256(&'static str),
    /// A list with "checksum  file name" lines, for a download that is always the newest version.
    ListedAt(&'static str),
}

enum Pack {
    Exe,
    /// A zip with everything the program needs.
    Zip,
    /// A zip of which only this file is needed.
    ZipEntry(&'static str),
}

/// Always the newest: YouTube changes often, and older versions stop working.
/// The unpacked version starts four times faster than the single exe.
pub static YT_DLP: Tool = Tool {
    name: "yt-dlp",
    url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_win.zip",
    checksum: Checksum::ListedAt("https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS"),
    pack: Pack::Zip,
    version_arg: "--version",
    mb: 24,
};

static FFMPEG: Tool = Tool {
    name: "ffmpeg",
    url: "https://github.com/shaka-project/static-ffmpeg-binaries/releases/download/n8.1.2-2/ffmpeg-win-x64.exe",
    checksum: Checksum::Sha256("e86f2793c73ae6ab4256428a7b5a75a3d323fcd743a7272a948e77f916a87da0"),
    pack: Pack::Exe,
    version_arg: "-version",
    mb: 54,
};

static NODE: Tool = Tool {
    name: "node",
    url: "https://nodejs.org/dist/v26.15.1/node-v26.15.1-win-x64.zip",
    checksum: Checksum::Sha256("d2547f11d5f9b9d227c73ae32ce7c47ea9acfdf1fe77421268909c5e0c37de1e"),
    pack: Pack::ZipEntry("node-v26.15.1-win-x64/node.exe"),
    version_arg: "--version",
    mb: 41,
};

pub enum State {
    Idle,
    /// What is being installed, such as "ffmpeg (2 of 3)".
    Installing(String),
    Failed(String),
}

/// The running download.
pub static PROGRESS: net::Progress = net::Progress::new();

/// The tools this PC does not have yet.
pub fn missing() -> Vec<&'static Tool> {
    let t = net::tools();
    let all = [(&YT_DLP, &t.yt_dlp), (&FFMPEG, &t.ffmpeg), (&NODE, &t.node)];
    all.into_iter().filter(|(_, found)| found.is_none()).map(|(tool, _)| tool).collect()
}

/// Whether yt-dlp is the copy that Sigil downloaded, which nothing else keeps up to date.
pub fn own_yt_dlp() -> bool {
    net::tools().yt_dlp.as_ref().is_some_and(|exe| net::own_places("tools").iter().any(|dir| exe.starts_with(dir)))
}

/// "yt-dlp, ffmpeg and node (119 MB)"
pub fn describe(tools: &[&Tool]) -> String {
    let names: Vec<&str> = tools.iter().map(|t| t.name).collect();
    let names = match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    };
    format!("{names} ({} MB)", tools.iter().map(|t| t.mb).sum::<u32>())
}

/// Downloads the newest version of each tool, one after another. `step` hears which one is next.
pub fn install(tools: &[&Tool], step: impl Fn(String)) -> Result<(), String> {
    let dir = net::own_dir("tools");
    for (i, tool) in tools.iter().enumerate() {
        PROGRESS.start(0);
        step(format!("{} ({} of {})", tool.name, i + 1, tools.len()));
        tool.install(&dir).map_err(|e| format!("{}: {e}", tool.name))?;
        net::find_tools();
    }
    Ok(())
}

impl Tool {
    fn install(&self, dir: &Path) -> Result<(), String> {
        let part = dir.join(format!("{}.part", self.name));
        let new = dir.join(format!("{}.new", self.name));
        // Left behind when an earlier try was cut off.
        let _ = std::fs::remove_dir_all(&new);
        let result = self.fetch(&part, &new).and_then(|()| replace(&dir.join(self.name), &new));
        let _ = std::fs::remove_file(&part);
        let _ = std::fs::remove_dir_all(&new);
        result
    }

    /// Downloads and unpacks the tool into the folder `new`, and makes sure that it runs here.
    fn fetch(&self, part: &Path, new: &Path) -> Result<(), String> {
        let exe = new.join(format!("{}.exe", self.name));
        std::fs::create_dir_all(new).map_err(|e| format!("Cannot make {}: {e}", new.display()))?;
        net::download(self.url, &self.sha256()?, part, &PROGRESS)?;
        match self.pack {
            Pack::Exe => std::fs::rename(part, &exe).map_err(|e| e.to_string())?,
            Pack::Zip => open_zip(part)?.extract(new).map_err(|e| e.to_string())?,
            Pack::ZipEntry(name) => {
                let mut zip = open_zip(part)?;
                let mut entry = zip.by_name(name).map_err(|e| e.to_string())?;
                let mut out = File::create(&exe).map_err(|e| e.to_string())?;
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            }
        }
        let out = net::command(&exe).arg(self.version_arg).output().map_err(|e| format!("Windows cannot start it: {e}"))?;
        if out.status.success() { Ok(()) } else { Err(format!("It does not run on this PC: {}", net::last_error_line(&out.stderr))) }
    }

    fn sha256(&self) -> Result<String, String> {
        match self.checksum {
            Checksum::Sha256(sum) => Ok(sum.to_string()),
            Checksum::ListedAt(url) => {
                let file = self.url.rsplit('/').next().unwrap_or_default();
                find_checksum(&net::get_text(url)?, file).ok_or_else(|| format!("No checksum for {file}."))
            }
        }
    }
}

fn find_checksum(list: &str, file: &str) -> Option<String> {
    list.lines().filter_map(|l| l.split_once(char::is_whitespace)).find(|(_, name)| name.trim() == file).map(|(sum, _)| sum.to_string())
}

fn open_zip(path: &Path) -> Result<zip::ZipArchive<File>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    zip::ZipArchive::new(file).map_err(|e| e.to_string())
}

/// Puts the folder `new` in place of `place`. When that fails, the old folder stays.
fn replace(place: &Path, new: &Path) -> Result<(), String> {
    let old = place.with_extension("old");
    let _ = std::fs::remove_dir_all(&old);
    let update = place.exists();
    if update {
        rename(place, &old).map_err(|e| format!("The old version is still in use. Try again when no song is loading. ({e})"))?;
    }
    if let Err(e) = rename(new, place) {
        if update {
            let _ = rename(&old, place);
        }
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Renames a folder. Windows refuses while a program in it runs (a song that is loading) or
/// a virus scanner reads it, so this tries for half a minute.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 120;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if tries > 0 && e.kind() != std::io::ErrorKind::NotFound => {
                tries -= 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_checksum_of_the_exact_file() {
        let list = "aa  yt-dlp.exe\nbb  yt-dlp_win.zip\ncc  yt-dlp_win_arm64.zip\n";
        assert_eq!(find_checksum(list, "yt-dlp_win.zip").as_deref(), Some("bb"));
        assert_eq!(find_checksum(list, "yt-dlp"), None);
    }

    #[test]
    fn describes_what_is_downloaded() {
        assert_eq!(describe(&[&YT_DLP, &FFMPEG, &NODE]), "yt-dlp, ffmpeg and node (119 MB)");
        assert_eq!(describe(&[&NODE]), "node (41 MB)");
    }

    #[test]
    fn replace_installs_updates_and_rolls_back() {
        let dir = std::env::temp_dir().join(format!("sigil-tools-{}", std::process::id()));
        let (place, new) = (dir.join("yt-dlp"), dir.join("yt-dlp.new"));
        let write = |text: &str| {
            std::fs::create_dir_all(&new).unwrap();
            std::fs::write(new.join("a.exe"), text).unwrap();
        };
        write("one");
        replace(&place, &new).unwrap();
        assert_eq!(std::fs::read(place.join("a.exe")).unwrap(), b"one");
        write("two");
        replace(&place, &new).unwrap();
        assert_eq!(std::fs::read(place.join("a.exe")).unwrap(), b"two");
        assert!(!dir.join("yt-dlp.old").exists());
        // Nothing to put there: the version in place has to survive.
        assert!(replace(&place, &new).is_err());
        assert_eq!(std::fs::read(place.join("a.exe")).unwrap(), b"two");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Downloads all three tools (119 MB) and starts them. Run with `--ignored`.
    #[test]
    #[ignore]
    fn live_install() {
        let dir = std::env::temp_dir().join(format!("sigil-live-tools-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for tool in [&YT_DLP, &FFMPEG, &NODE] {
            tool.install(&dir).unwrap_or_else(|e| panic!("{}: {e}", tool.name));
            assert!(dir.join(tool.name).join(format!("{}.exe", tool.name)).is_file());
        }
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["ffmpeg", "node", "yt-dlp"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
