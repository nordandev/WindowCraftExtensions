// Made by Nordan
//! One video through yt-dlp, as MP4 or as MP3.
//!
//! yt-dlp ignores every config file and runs without a cache, a cookie jar
//! or a browser profile. It writes no info JSON, description, thumbnail,
//! subtitles or comments, and embeds nothing. Only YouTube is contacted.

use crate::tools::{Tools, last_line};
use crate::{Error, Result};
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Mp4,
    Mp3,
}

impl Format {
    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "mp4" => Some(Self::Mp4),
            "mp3" => Some(Self::Mp3),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    /// Share of the current part, and which part it is. MP4 usually comes as
    /// a video part followed by a sound part.
    Downloading(f64, u32),
    /// ffmpeg merges the parts or converts the sound.
    Converting,
}

/// Accepts youtube.com, its mobile, music and no-cookie hosts, and youtu.be.
pub fn is_youtube_url(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.len() > 2048 || text.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(rest) = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://")) else {
        return false;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    let host = host.split(':').next().unwrap_or_default();
    let path = &rest[end..];
    let base = ["www.", "m.", "music."].iter().fold(host, |host, prefix| host.strip_prefix(prefix).unwrap_or(host));
    matches!(base, "youtube.com" | "youtu.be" | "youtube-nocookie.com") && path.len() > 1
}

fn format_args(format: Format) -> &'static [&'static str] {
    match format {
        // H.264 and AAC first, so the file plays everywhere, including the
        // Windows Photos app and phones. Bitexact output keeps the ffmpeg
        // version out of the file; the LAME tag of an MP3 would carry it
        // otherwise, for example "Lavc63.26".
        Format::Mp4 => &[
            "-f",
            "bv*+ba/b",
            "-S",
            "vcodec:h264,acodec:aac",
            "--merge-output-format",
            "mp4",
            "--remux-video",
            "mp4",
            "--postprocessor-args",
            "Merger+ffmpeg_o:-fflags +bitexact -flags:v +bitexact -flags:a +bitexact",
        ],
        Format::Mp3 => &[
            "-f",
            "ba/b",
            "--extract-audio",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
            "--postprocessor-args",
            "ExtractAudio+ffmpeg_o:-fflags +bitexact -flags:a +bitexact",
        ],
    }
}

/// Parses `WCP <downloaded> <total> <estimate>` from the progress template.
fn parse_progress(line: &str) -> Option<(f64, Option<f64>)> {
    let mut parts = line.strip_prefix("WCP ")?.split_whitespace();
    let downloaded = parts.next()?.parse::<f64>().ok()?;
    let total = parts.next().and_then(|value| value.parse::<f64>().ok());
    let estimate = parts.next().and_then(|value| value.parse::<f64>().ok());
    Some((downloaded, total.or(estimate).filter(|total| *total > 0.0)))
}

/// Downloads `url` into `finished`, with parts and fragments in `staging`,
/// and returns the file.
pub fn download(tools: &Tools, url: &str, format: Format, finished: &Path, staging: &Path, progress: &mut dyn FnMut(Stage)) -> Result<PathBuf> {
    let ffmpeg_dir = tools.ffmpeg_dir.display().to_string();
    let js_runtime = format!("deno:{}", tools.deno.display());
    let home = format!("home:{}", finished.display());
    let temp = format!("temp:{}", staging.display());
    let mut args: Vec<&str> = vec![
        "--ignore-config",
        "--no-cache-dir",
        "--no-cookies",
        "--no-cookies-from-browser",
        "--no-playlist",
        "--no-mtime",
        "--no-write-info-json",
        "--no-write-description",
        "--no-write-thumbnail",
        "--no-write-subs",
        "--no-write-auto-subs",
        "--no-write-comments",
        "--no-embed-metadata",
        "--no-embed-thumbnail",
        "--no-embed-chapters",
        "--no-embed-subs",
        "--no-embed-info-json",
        "--windows-filenames",
        "--encoding",
        "utf-8",
        "--newline",
        "--progress",
        "--no-simulate",
        "--progress-template",
        "download:WCP %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s",
        "--print",
        "after_move:WCF %(filepath)s",
        "--ffmpeg-location",
        ffmpeg_dir.as_str(),
        "--js-runtimes",
        js_runtime.as_str(),
        "-P",
        home.as_str(),
        "-P",
        temp.as_str(),
        "-o",
        // The video id would put the link back into the file name.
        "%(title).150B.%(ext)s",
    ];
    args.extend_from_slice(format_args(format));
    // The URL can never be read as an option.
    args.extend_from_slice(&["--", url]);

    // yt-dlp unpacks itself into TEMP, and Deno keeps a cache in DENO_DIR.
    // Both point into the staging folder, which is emptied after every
    // download and, after a cancelled one, before the next.
    let temp_dir = staging.join("tmp");
    let deno_dir = staging.join("deno");
    for dir in [&temp_dir, &deno_dir] {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir.display().to_string(), e))?;
    }
    let mut child = Command::new(&tools.yt_dlp)
        .args(&args)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .env("TEMP", &temp_dir)
        .env("TMP", &temp_dir)
        .env("DENO_DIR", &deno_dir)
        .env("DENO_NO_UPDATE_CHECK", "1")
        .env("DENO_NO_PROMPT", "1")
        .env("DENO_NO_PACKAGE_JSON", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| Error::io(tools.yt_dlp.display().to_string(), e))?;
    let mut stderr_pipe = child.stderr.take();
    let errors = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    });

    let mut saved: Option<PathBuf> = None;
    let mut part = 1u32;
    let mut last = 0.0f64;
    let mut converting = false;
    if let Some(stdout) = child.stdout.take() {
        // Read as bytes, so a line that is not UTF-8 cannot stop the reading
        // and leave yt-dlp blocked on a full pipe.
        for line in BufReader::new(stdout).split(b'\n') {
            let Ok(line) = line else { break };
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end_matches('\r');
            if let Some((downloaded, total)) = parse_progress(line) {
                if downloaded + 1.0 < last {
                    part += 1;
                }
                last = downloaded;
                if let Some(total) = total {
                    progress(Stage::Downloading((downloaded / total).clamp(0.0, 1.0), part));
                }
            } else if let Some(path) = line.strip_prefix("WCF ") {
                saved = Some(PathBuf::from(path.trim()));
            } else if !converting && (line.starts_with("[Merger]") || line.starts_with("[ExtractAudio]")) {
                converting = true;
                progress(Stage::Converting);
            }
        }
    }
    let status = child.wait().map_err(|e| Error::io("yt-dlp", e))?;
    let stderr = errors.join().unwrap_or_default();
    if !status.success() {
        let text = String::from_utf8_lossy(&stderr);
        let detail = text.lines().rev().find(|line| line.starts_with("ERROR:")).map_or_else(|| last_line(&stderr), |line| line.trim().to_owned());
        return Err(Error::YtDlp(detail));
    }
    // The file must have landed where it was sent.
    saved.filter(|path| path.is_file() && path.parent() == Some(finished)).ok_or(Error::NothingSaved)
}

/// `name.ext` in `folder`, or `name (2).ext` and up when that is taken.
pub fn free_path(folder: &Path, name: &str) -> PathBuf {
    let name = Path::new(name);
    let stem = name.file_stem().map_or_else(|| "video".into(), |stem| stem.to_string_lossy().into_owned());
    let extension = name.extension().map(|extension| format!(".{}", extension.to_string_lossy())).unwrap_or_default();
    let mut candidate = folder.join(format!("{stem}{extension}"));
    let mut number = 2;
    while candidate.exists() {
        candidate = folder.join(format!("{stem} ({number}){extension}"));
        number += 1;
    }
    candidate
}

/// Moves `file` into `folder` as `name`, or under a free name next to it.
pub fn move_into(file: &Path, folder: &Path, name: &str) -> Result<PathBuf> {
    let target = free_path(folder, name);
    if std::fs::rename(file, &target).is_err() {
        // The folder can be on another drive, where a rename cannot work.
        std::fs::copy(file, &target).map_err(|e| Error::io(target.display().to_string(), e))?;
        let _ = std::fs::remove_file(file);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_youtube_links_only() {
        for good in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://m.youtube.com/watch?v=abc",
            "https://music.youtube.com/watch?v=abc",
            "https://www.youtube.com/shorts/abc",
            "http://youtube.com/watch?v=abc",
            "  https://www.youtube-nocookie.com/embed/abc  ",
        ] {
            assert!(is_youtube_url(good), "{good}");
        }
        for bad in [
            "",
            "youtube.com/watch?v=abc",
            "https://www.youtube.com",
            "https://www.youtube.com/",
            "https://evil.example/youtube.com/watch",
            "https://youtube.com.evil.example/watch?v=a",
            "https://notyoutube.com/watch?v=a",
            "--exec calc https://youtu.be/a",
            "file:///C:/Windows/win.ini",
        ] {
            assert!(!is_youtube_url(bad), "{bad}");
        }
    }

    #[test]
    fn a_taken_name_gets_a_number_and_the_move_keeps_the_file() {
        let staging = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Me at the zoo.mp3"), b"older").unwrap();
        std::fs::write(folder.path().join("Me at the zoo (2).mp3"), b"older").unwrap();
        let fresh = staging.path().join("Me at the zoo-clean.mp3");
        std::fs::write(&fresh, b"new").unwrap();

        let moved = move_into(&fresh, folder.path(), "Me at the zoo.mp3").unwrap();
        assert_eq!(moved, folder.path().join("Me at the zoo (3).mp3"));
        assert_eq!(std::fs::read(&moved).unwrap(), b"new");
        assert!(!fresh.exists());
        assert_eq!(std::fs::read(folder.path().join("Me at the zoo.mp3")).unwrap(), b"older");
        assert_eq!(free_path(folder.path(), "clip.mp4"), folder.path().join("clip.mp4"));
    }

    #[test]
    fn reads_progress_lines() {
        assert_eq!(parse_progress("WCP 512 1024 NA"), Some((512.0, Some(1024.0))));
        assert_eq!(parse_progress("WCP 512 NA 2048.5"), Some((512.0, Some(2048.5))));
        assert_eq!(parse_progress("WCP 512 NA NA"), Some((512.0, None)));
        assert_eq!(parse_progress("[download] 5%"), None);
    }

    #[test]
    fn only_the_two_formats_are_known() {
        assert_eq!(Format::from_value("mp4"), Some(Format::Mp4));
        assert_eq!(Format::from_value("mp3"), Some(Format::Mp3));
        assert_eq!(Format::from_value("webm"), None);
    }
}
