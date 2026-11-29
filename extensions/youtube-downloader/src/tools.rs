// Made by Nordan
//! yt-dlp, ffmpeg and Deno, fetched on the first download.
//!
//! The tools come from their official GitHub releases. Each file is checked
//! against the SHA-256 that GitHub keeps for the release asset, or against
//! the checksum file of the release when GitHub has none. They live in the
//! `data` folder next to the exe. WindowCraft locks the extension folder to
//! Administrators and keeps `data` when it updates the extension, and
//! uninstalling the extension deletes all of it.
//!
//! Downloads go through the `curl.exe` and unpacking through the `tar.exe`
//! of Windows, so the exe carries no HTTP, TLS or zip code.

use crate::{Error, Result};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// yt-dlp follows YouTube's changes closely, so a new release is looked for
/// once a day.
const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const USER_AGENT: &str = "WindowCraft-youtube-downloader";
const ARM: bool = cfg!(target_arch = "aarch64");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    YtDlp,
    Ffmpeg,
    Deno,
}

impl Tool {
    pub const ALL: [Self; 3] = [Self::YtDlp, Self::Ffmpeg, Self::Deno];

    pub fn name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
            Self::Deno => "Deno",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Bytes received and the size, when known.
    Fetching(Tool, u64, Option<u64>),
    Unpacking(Tool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    pub yt_dlp: PathBuf,
    pub ffmpeg_dir: PathBuf,
    pub deno: PathBuf,
}

impl Tools {
    pub fn in_dir(dir: &Path) -> Self {
        Self { yt_dlp: dir.join("yt-dlp.exe"), ffmpeg_dir: dir.join("ffmpeg"), deno: dir.join("deno.exe") }
    }

    fn has(&self, tool: Tool) -> bool {
        match tool {
            Tool::YtDlp => self.yt_dlp.is_file(),
            Tool::Ffmpeg => self.ffmpeg_dir.join("ffmpeg.exe").is_file() && self.ffmpeg_dir.join("ffprobe.exe").is_file(),
            Tool::Deno => self.deno.is_file(),
        }
    }
}

/// Where a tool comes from.
struct Source {
    tool: Tool,
    /// `owner/name` on GitHub.
    repo: &'static str,
    /// A fixed tag, or the latest release when empty.
    tag: &'static str,
    asset: &'static str,
    /// Checksum file of the release, for when GitHub lists no digest.
    sums: &'static str,
}

fn source(tool: Tool) -> Source {
    match tool {
        Tool::YtDlp => Source {
            tool,
            repo: "yt-dlp/yt-dlp",
            tag: "",
            asset: if ARM { "yt-dlp_arm64.exe" } else { "yt-dlp.exe" },
            sums: "SHA2-256SUMS",
        },
        Tool::Ffmpeg => Source {
            tool,
            repo: "yt-dlp/FFmpeg-Builds",
            tag: "latest",
            asset: if ARM { "ffmpeg-master-latest-winarm64-gpl-shared.zip" } else { "ffmpeg-master-latest-win64-gpl-shared.zip" },
            sums: "checksums.sha256",
        },
        Tool::Deno => Source {
            tool,
            repo: "denoland/deno",
            tag: "",
            asset: if ARM { "deno-aarch64-pc-windows-msvc.zip" } else { "deno-x86_64-pc-windows-msvc.zip" },
            sums: if ARM { "deno-aarch64-pc-windows-msvc.zip.sha256sum" } else { "deno-x86_64-pc-windows-msvc.zip.sha256sum" },
        },
    }
}

impl Source {
    fn release_api(&self) -> String {
        if self.tag.is_empty() {
            format!("https://api.github.com/repos/{}/releases/latest", self.repo)
        } else {
            format!("https://api.github.com/repos/{}/releases/tags/{}", self.repo, self.tag)
        }
    }

    fn direct(&self, asset: &str) -> String {
        if self.tag.is_empty() {
            format!("https://github.com/{}/releases/latest/download/{asset}", self.repo)
        } else {
            format!("https://github.com/{}/releases/download/{}/{asset}", self.repo, self.tag)
        }
    }
}

/// Makes sure every tool is in `dir`, and replaces yt-dlp when a newer
/// release is out. A failed check keeps the yt-dlp that is there.
pub fn ensure(dir: &Path, progress: &mut dyn FnMut(Stage)) -> std::result::Result<Tools, (Tool, Error)> {
    let tools = Tools::in_dir(dir);
    std::fs::create_dir_all(dir).map_err(|e| (Tool::YtDlp, Error::io(dir.display().to_string(), e)))?;
    for tool in Tool::ALL {
        let source = source(tool);
        if !tools.has(tool) {
            let tag = fetch_tool(&source, dir, &tools, progress).map_err(|error| (tool, error))?;
            if tool == Tool::YtDlp {
                write_tag(dir, &tag);
            }
        } else if tool == Tool::YtDlp && check_due(dir) {
            let known = std::fs::read_to_string(tag_file(dir)).unwrap_or_default();
            match api_json(&source.release_api()) {
                Ok(release) if release_tag(&release).is_some_and(|tag| tag == known.trim()) => write_tag(dir, known.trim()),
                Ok(_) => {
                    if let Ok(tag) = fetch_tool(&source, dir, &tools, progress) {
                        write_tag(dir, &tag);
                    }
                }
                Err(_) => {}
            }
        }
    }
    Ok(tools)
}

fn tag_file(dir: &Path) -> PathBuf {
    dir.join("yt-dlp.tag")
}

fn write_tag(dir: &Path, tag: &str) {
    let _ = std::fs::write(tag_file(dir), tag);
}

fn check_due(dir: &Path) -> bool {
    std::fs::metadata(tag_file(dir))
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_none_or(|age| age > CHECK_EVERY)
}

fn release_tag(release: &serde_json::Value) -> Option<&str> {
    release.get("tag_name")?.as_str()
}

/// An asset of a release, as the REST API lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Asset {
    api_url: String,
    size: Option<u64>,
    /// The SHA-256 GitHub computed when the file was uploaded.
    sha256: Option<String>,
}

fn find_asset(release: &serde_json::Value, name: &str) -> Option<Asset> {
    let asset = release.get("assets")?.as_array()?.iter().find(|asset| asset.get("name").and_then(serde_json::Value::as_str) == Some(name))?;
    let api_url = asset.get("url")?.as_str()?;
    if !api_url.starts_with("https://api.github.com/") {
        return None;
    }
    Some(Asset {
        api_url: api_url.to_owned(),
        size: asset.get("size").and_then(serde_json::Value::as_u64),
        sha256: asset
            .get("digest")
            .and_then(serde_json::Value::as_str)
            .and_then(|digest| digest.strip_prefix("sha256:"))
            .filter(|hash| is_hash(hash))
            .map(str::to_ascii_lowercase),
    })
}

fn is_hash(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Finds the SHA-256 of `asset` in a checksum file. yt-dlp and ffmpeg list
/// `<hash>  <name>` per line; Deno's file holds a single hash.
fn find_hash(sums: &str, asset: &str) -> Option<String> {
    let named = sums.lines().find_map(|line| {
        let mut tokens = line.split_whitespace();
        let hash = tokens.next().filter(|token| is_hash(token))?;
        tokens.any(|name| name.trim_start_matches('*') == asset).then(|| hash.to_ascii_lowercase())
    });
    named.or_else(|| {
        let hashes: Vec<&str> = sums.split(|c: char| !c.is_ascii_hexdigit()).filter(|token| is_hash(token)).collect();
        (hashes.len() == 1).then(|| hashes[0].to_ascii_lowercase())
    })
}

/// Downloads, checks and puts one tool in place. Returns the release tag.
fn fetch_tool(source: &Source, dir: &Path, tools: &Tools, progress: &mut dyn FnMut(Stage)) -> Result<String> {
    let file = dir.join(format!("{}.download", source.asset));
    let _ = std::fs::remove_file(&file);
    // The release download links on github.com have failed for hours while
    // the API still served the same files, so the API goes first.
    let tag = match through_api(source, &file, progress) {
        Ok(tag) => tag,
        Err(error @ Error::Checksum { .. }) => return Err(error),
        Err(_) => {
            directly(source, &file, progress)?;
            String::new()
        }
    };
    let result = place(source.tool, &file, dir, tools, progress);
    let _ = std::fs::remove_file(&file);
    result.map(|()| tag)
}

fn through_api(source: &Source, file: &Path, progress: &mut dyn FnMut(Stage)) -> Result<String> {
    let release = api_json(&source.release_api())?;
    let asset = find_asset(&release, source.asset).ok_or_else(|| Error::Failed(format!("{} is not in the release", source.asset)))?;
    let hash = match &asset.sha256 {
        Some(hash) => hash.clone(),
        None => {
            let sums = find_asset(&release, source.sums).ok_or_else(|| Error::Failed(format!("{} is not in the release", source.sums)))?;
            let text = String::from_utf8_lossy(&curl_text(&sums.api_url, "application/octet-stream")?).into_owned();
            find_hash(&text, source.asset).ok_or_else(|| Error::Failed(format!("no SHA-256 for {}", source.asset)))?
        }
    };
    curl_file(&asset.api_url, "application/octet-stream", file, asset.size, &mut |received, total| {
        progress(Stage::Fetching(source.tool, received, total));
    })?;
    verify(file, &hash)?;
    Ok(release_tag(&release).unwrap_or_default().to_owned())
}

fn directly(source: &Source, file: &Path, progress: &mut dyn FnMut(Stage)) -> Result<()> {
    let sums = String::from_utf8_lossy(&curl_text(&source.direct(source.sums), "*/*")?).into_owned();
    let hash = find_hash(&sums, source.asset).ok_or_else(|| Error::Failed(format!("no SHA-256 for {}", source.asset)))?;
    curl_file(&source.direct(source.asset), "*/*", file, None, &mut |received, total| {
        progress(Stage::Fetching(source.tool, received, total));
    })?;
    verify(file, &hash)
}

fn verify(file: &Path, expected: &str) -> Result<()> {
    let actual = sha256(file)?;
    if actual == expected {
        Ok(())
    } else {
        let _ = std::fs::remove_file(file);
        Err(Error::Checksum { file: file.display().to_string(), expected: expected.to_owned(), actual })
    }
}

fn sha256(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).map_err(|e| Error::io(path.display().to_string(), e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer).map_err(|e| Error::io(path.display().to_string(), e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Moves a checked download where the tool belongs.
fn place(tool: Tool, file: &Path, dir: &Path, tools: &Tools, progress: &mut dyn FnMut(Stage)) -> Result<()> {
    match tool {
        Tool::YtDlp => replace(file, &tools.yt_dlp),
        Tool::Deno => {
            progress(Stage::Unpacking(tool));
            let unpacked = dir.join("deno-unpack");
            let _ = std::fs::remove_dir_all(&unpacked);
            let result = unpack(file, &unpacked).and_then(|()| replace(&unpacked.join("deno.exe"), &tools.deno));
            let _ = std::fs::remove_dir_all(&unpacked);
            result
        }
        Tool::Ffmpeg => {
            progress(Stage::Unpacking(tool));
            unpack_ffmpeg(file, dir, &tools.ffmpeg_dir)
        }
    }
}

fn replace(from: &Path, to: &Path) -> Result<()> {
    let _ = std::fs::remove_file(to);
    std::fs::rename(from, to).map_err(|e| Error::io(to.display().to_string(), e))
}

/// Unpacks a zip with the `tar.exe` of Windows.
fn unpack(archive: &Path, into: &Path) -> Result<()> {
    std::fs::create_dir_all(into).map_err(|e| Error::io(into.display().to_string(), e))?;
    let output = Command::new(system32("tar.exe"))
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| Error::io("tar.exe", e))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::Failed(format!("tar.exe {}: {}", output.status.code().unwrap_or(-1), last_line(&output.stderr))))
    }
}

/// Keeps `ffmpeg.exe`, `ffprobe.exe` and their DLLs. `ffplay.exe`, the
/// headers, the docs and the import libraries are dropped.
fn unpack_ffmpeg(archive: &Path, dir: &Path, target: &Path) -> Result<()> {
    let staging = dir.join("ffmpeg-unpack");
    let _ = std::fs::remove_dir_all(&staging);
    let result = (|| {
        unpack(archive, &staging)?;
        let bin = std::fs::read_dir(&staging)
            .map_err(|e| Error::io(staging.display().to_string(), e))?
            .filter_map(std::result::Result::ok)
            .map(|entry| entry.path().join("bin"))
            .find(|bin| bin.join("ffmpeg.exe").is_file())
            .ok_or_else(|| Error::Failed("ffmpeg.exe is not in the archive".to_owned()))?;
        let _ = std::fs::remove_dir_all(target);
        std::fs::create_dir_all(target).map_err(|e| Error::io(target.display().to_string(), e))?;
        for entry in std::fs::read_dir(&bin).map_err(|e| Error::io(bin.display().to_string(), e))?.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name == "ffmpeg.exe" || name == "ffprobe.exe" || name.ends_with(".dll") {
                let destination = target.join(entry.file_name());
                std::fs::rename(entry.path(), &destination).map_err(|e| Error::io(destination.display().to_string(), e))?;
            }
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&staging);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(target);
    }
    result
}

pub fn system32(program: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    root.join("System32").join(program)
}

use std::os::windows::process::CommandExt;

/// The URL goes last; every URL here starts with https:// and is built in
/// this file, so it cannot be read as an option.
fn curl_command(url: &str, accept: &str, output: Option<&Path>) -> Command {
    let mut command = Command::new(system32("curl.exe"));
    command
        .args(["--silent", "--show-error", "--fail", "--location"])
        // Only HTTPS, also after a redirect.
        .args(["--proto", "=https", "--proto-redir", "=https"])
        // 408, 429 and 5xx answers and timeouts get three more tries.
        .args(["--retry", "3", "--retry-delay", "2", "--connect-timeout", "30"])
        // A download that stalls for a minute ends.
        .args(["--speed-limit", "1", "--speed-time", "60"])
        .args(["--user-agent", USER_AGENT, "--header"])
        .arg(format!("Accept: {accept}"));
    if let Some(file) = output {
        command.arg("--output").arg(file);
    }
    command
        .arg(url)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}

fn curl_failed(code: Option<i32>, stderr: &[u8]) -> Error {
    Error::Failed(format!("curl {}: {}", code.unwrap_or(-1), last_line(stderr)))
}

fn curl_text(url: &str, accept: &str) -> Result<Vec<u8>> {
    let output = curl_command(url, accept, None).stdout(Stdio::piped()).stderr(Stdio::piped()).output().map_err(|e| Error::io("curl.exe", e))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(curl_failed(output.status.code(), &output.stderr))
    }
}

fn api_json(url: &str) -> Result<serde_json::Value> {
    let body = curl_text(url, "application/vnd.github+json")?;
    serde_json::from_slice(&body).map_err(|error| Error::Failed(format!("{url}: {error}")))
}

/// Downloads into `file` and reports its size as it grows.
fn curl_file(url: &str, accept: &str, file: &Path, size: Option<u64>, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<()> {
    let mut child = curl_command(url, accept, Some(file))
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::io("curl.exe", e))?;
    let mut shown = None;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| Error::io("curl.exe", e))? {
            break status;
        }
        let received = std::fs::metadata(file).map_or(0, |meta| meta.len());
        if shown != Some(received) {
            shown = Some(received);
            progress(received, size);
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    let mut stderr = Vec::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_end(&mut stderr);
    }
    if status.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(file);
        Err(curl_failed(status.code(), &stderr))
    }
}

pub fn last_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_hashes_in_every_checksum_layout() {
        let ytdlp = "f5389d3698ecde4ef06f4e6b1ce0294fe9ac1396228c8990b8d3416d6d177a7d  yt-dlp.exe\n\
                     0066dbac3c124028e2dcae2a197fccee33cd91f456313d24f7af89fd54590e98  yt-dlp_arm64.exe\n";
        assert_eq!(find_hash(ytdlp, "yt-dlp_arm64.exe").as_deref(), Some("0066dbac3c124028e2dcae2a197fccee33cd91f456313d24f7af89fd54590e98"));
        assert!(find_hash(ytdlp, "yt-dlp_x86.exe").is_none());
        let deno = "Algorithm : SHA256\r\nHash      : CBA84B26E0DF5AE7F74FC66B86A95B866872A86292EBD84FA1E959927EDD93BF\r\nPath      : C:\\a\\deno.zip\r\n";
        assert_eq!(find_hash(deno, "deno-x86_64-pc-windows-msvc.zip").as_deref(), Some("cba84b26e0df5ae7f74fc66b86a95b866872a86292ebd84fa1e959927edd93bf"));
    }

    #[test]
    fn reads_assets_and_digests_from_the_release_api() {
        let release: serde_json::Value = serde_json::from_str(
            r#"{"tag_name":"2026.10.26","assets":[
            {"name":"SHA2-256SUMS","url":"https://api.github.com/repos/yt-dlp/yt-dlp/releases/assets/679669608","digest":null,"size":900},
            {"name":"yt-dlp.exe","url":"https://api.github.com/repos/yt-dlp/yt-dlp/releases/assets/679669633","size":18000000,"digest":"sha256:F5389D3698ECDE4EF06F4E6B1CE0294FE9AC1396228C8990B8D3416D6D177A7D"},
            {"name":"evil.exe","url":"https://example.com/evil.exe"}]}"#,
        )
        .unwrap();
        let exe = find_asset(&release, "yt-dlp.exe").unwrap();
        assert_eq!(exe.api_url, "https://api.github.com/repos/yt-dlp/yt-dlp/releases/assets/679669633");
        assert_eq!(exe.size, Some(18_000_000));
        assert_eq!(exe.sha256.as_deref(), Some("f5389d3698ecde4ef06f4e6b1ce0294fe9ac1396228c8990b8d3416d6d177a7d"));
        assert_eq!(find_asset(&release, "SHA2-256SUMS").unwrap().sha256, None);
        assert!(find_asset(&release, "yt-dlp_x86.exe").is_none());
        assert!(find_asset(&release, "evil.exe").is_none());
        assert_eq!(release_tag(&release), Some("2026.10.26"));
    }

    #[test]
    fn a_wrong_hash_deletes_the_download() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tool.download");
        std::fs::write(&file, b"").unwrap();
        assert!(verify(&file, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855").is_ok());
        assert!(matches!(verify(&file, &"0".repeat(64)), Err(Error::Checksum { .. })));
        assert!(!file.exists());
    }

    #[test]
    fn the_daily_check_follows_the_tag_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(check_due(dir.path()));
        write_tag(dir.path(), "2026.11.20");
        assert!(!check_due(dir.path()));
    }
}
