// Made by Nordan
//! Saves one YouTube video as MP4, or only its sound as MP3.
//!
//! WindowCraft runs `youtube-downloader.exe --json --lang <tag> --to <mp4|mp3>
//! --out <folder> -- <link>`. The first run fetches yt-dlp, ffmpeg and Deno
//! into the `data` folder next to the exe, see `tools`. Parts go to
//! `data\staging`, the finished file is cleaned there by the code of the
//! metadata stripper, and only then moved into the chosen folder.

#[allow(dead_code)]
#[path = "../../metadata-stripper/src/containers.rs"]
mod containers;
#[allow(dead_code)]
#[path = "../../metadata-stripper/src/strip.rs"]
mod strip;
mod text;
mod tools;
mod youtube;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use text::{Text, fill};
use youtube::Format;

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
enum Error {
    Io { target: String, source: io::Error },
    Unsupported(String),
    Invalid(String),
    Checksum { file: String, expected: String, actual: String },
    /// curl, tar or GitHub, with the detail.
    Failed(String),
    /// The last error line of yt-dlp.
    YtDlp(String),
    NothingSaved,
}

impl Error {
    fn io(target: impl Into<String>, source: io::Error) -> Self {
        Self::Io { target: target.into(), source }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { target, source } => write!(f, "{target}: {source}"),
            Self::Unsupported(detail) => write!(f, "unsupported format: {detail}"),
            Self::Invalid(detail) => write!(f, "invalid value: {detail}"),
            Self::Checksum { file, expected, actual } => write!(f, "{file}: SHA-256 is {actual}, expected {expected}"),
            Self::Failed(detail) | Self::YtDlp(detail) => f.write_str(detail),
            Self::NothingSaved => f.write_str("no file"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, PartialEq, Eq)]
struct Args {
    json: bool,
    lang: String,
    format: Format,
    out: Option<PathBuf>,
    links: Vec<String>,
}

/// Arguments without the exe name. Everything after `--`, or the first
/// value that is not an option, is a link.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
    let mut args = args.into_iter().map(|arg| arg.to_string_lossy().into_owned()).peekable();
    let mut parsed = Args { json: false, lang: "en".into(), format: Format::Mp4, out: None, links: Vec::new() };
    let value = |args: &mut std::iter::Peekable<_>| -> Option<String> {
        let next: Option<&String> = args.peek();
        next.is_some_and(|value| !value.starts_with("--")).then(|| args.next()).flatten()
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--" => {
                parsed.links.extend(args.by_ref());
                break;
            }
            "--json" => parsed.json = true,
            "--lang" => parsed.lang = value(&mut args).unwrap_or_else(|| "en".into()),
            "--to" => parsed.format = value(&mut args).and_then(|value| Format::from_value(&value)).unwrap_or(Format::Mp4),
            "--out" => parsed.out = value(&mut args).map(PathBuf::from),
            _ => {
                parsed.links.push(arg);
                parsed.links.extend(args.by_ref());
                break;
            }
        }
    }
    parsed
}

struct Out<W: Write> {
    stdout: W,
    json: bool,
}

impl<W: Write> Out<W> {
    fn line(&mut self, value: serde_json::Value, plain: &str) {
        let _ = if self.json {
            serde_json::to_writer(&mut self.stdout, &value).map_err(io::Error::from).and_then(|()| writeln!(self.stdout))
        } else {
            writeln!(self.stdout, "{plain}")
        };
        let _ = self.stdout.flush();
    }

    fn progress(&mut self, share: f64, step: &str) {
        self.line(serde_json::json!({ "progress": share.clamp(0.0, 1.0), "step": step }), step);
    }

    fn summary(&mut self, text: &str) -> i32 {
        self.line(serde_json::json!({ "summary": text }), text);
        0
    }

    fn error(&mut self, text: &str) -> i32 {
        if self.json {
            self.line(serde_json::json!({ "error": text }), text);
        } else {
            eprintln!("{text}");
        }
        1
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_000_000.0)
}

fn tool_step(text: &Text, stage: tools::Stage) -> (f64, String) {
    match stage {
        tools::Stage::Fetching(tool, received, Some(total)) if total > 0 => {
            (received as f64 / total as f64, fill(text.fetching, &[tool.name(), &megabytes(received), &megabytes(total)]))
        }
        tools::Stage::Fetching(tool, received, _) => (0.0, fill(text.fetching_unknown, &[tool.name(), &megabytes(received)])),
        tools::Stage::Unpacking(tool) => (1.0, fill(text.unpacking, &[tool.name()])),
    }
}

/// The folder for the tools and the staging folder: `data` next to the exe.
fn data_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("data"))).unwrap_or_else(|| PathBuf::from("data"))
}

fn run(args: impl IntoIterator<Item = OsString>, stdout: impl Write, data: &Path) -> i32 {
    let args = parse_args(args);
    let text = Text::for_tag(&args.lang);
    let mut out = Out { stdout, json: args.json };
    let Some(link) = args.links.first().map(|link| link.trim().to_owned()).filter(|link| !link.is_empty()) else {
        return out.error(text.no_link);
    };
    if !youtube::is_youtube_url(&link) {
        return out.error(text.not_youtube);
    }
    let folder = args.out.clone().unwrap_or_else(|| PathBuf::from("."));
    if let Err(error) = std::fs::create_dir_all(&folder) {
        return out.error(&Error::io(folder.display().to_string(), error).to_string());
    }

    let tools = match tools::ensure(&data.join("tools"), &mut |stage| {
        let (share, step) = tool_step(&text, stage);
        out.progress(share, &step);
    }) {
        Ok(tools) => tools,
        Err((tool, error)) => return out.error(&fill(text.tool_failed, &[tool.name(), &error.to_string()])),
    };

    let staging = data.join("staging");
    let _ = std::fs::remove_dir_all(&staging);
    let result = save(&tools, &link, args.format, &folder, &staging, &text, &mut out);
    let _ = std::fs::remove_dir_all(&staging);
    match result {
        Ok(saved) => {
            let name = saved.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            out.summary(&fill(text.saved, &[&name, &folder.display().to_string()]))
        }
        Err(Error::YtDlp(detail)) => out.error(&fill(text.yt_dlp_failed, &[&detail])),
        Err(Error::NothingSaved) => out.error(text.nothing_saved),
        Err(error) => out.error(&error.to_string()),
    }
}

/// Downloads, cleans and moves the file. The user never sees an uncleaned
/// copy, and a name that is taken gets " (2)" instead of being reused.
fn save<W: Write>(tools: &tools::Tools, link: &str, format: Format, folder: &Path, staging: &Path, text: &Text, out: &mut Out<W>) -> Result<PathBuf> {
    let (finished, parts) = (staging.join("finished"), staging.join("parts"));
    for dir in [&finished, &parts] {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir.display().to_string(), e))?;
    }
    let file = youtube::download(tools, link, format, &finished, &parts, &mut |stage| match stage {
        youtube::Stage::Downloading(share, part) => match format {
            Format::Mp4 => out.progress(share, &fill(text.video_part, &[&part.to_string()])),
            Format::Mp3 => out.progress(share, text.sound),
        },
        youtube::Stage::Converting => out.progress(1.0, text.converting),
    })?;
    out.progress(1.0, text.cleaning);
    let clean = strip::strip_file(&file)?.output;
    let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
    youtube::move_into(&clean, folder, &name)
}

/// Puts this process in a job that ends every process it started once this
/// one ends. WindowCraft's Cancel ends this process, and yt-dlp, ffmpeg,
/// Deno and curl go with it.
fn end_children_with_me() {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: Plain Win32 calls with valid arguments. The job handle stays
    // open for the life of the process on purpose: closing it is what ends
    // the children.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return;
        }
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        if SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size) != 0 {
            AssignProcessToJobObject(job, GetCurrentProcess());
        }
    }
}

fn main() {
    end_children_with_me();
    std::process::exit(run(std::env::args_os().skip(1), io::stdout().lock(), &data_dir()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    fn lines(output: &[u8]) -> Vec<Value> {
        std::str::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }

    #[test]
    fn reads_the_options_windowcraft_passes() {
        let parsed = parse_args(args(&["--json", "--lang", "pl", "--to", "mp3", "--out", r"C:\Users\a\Downloads", "--", "https://youtu.be/a"]));
        assert_eq!(
            parsed,
            Args { json: true, lang: "pl".into(), format: Format::Mp3, out: Some(r"C:\Users\a\Downloads".into()), links: vec!["https://youtu.be/a".into()] }
        );
        assert_eq!(parse_args(args(&["--to", "webm", "x"])).format, Format::Mp4);
        assert_eq!(parse_args(args(&["--", "--json"])).links, ["--json"]);
        assert!(!parse_args(args(&["--", "--json"])).json);
        assert_eq!(parse_args(args(&["--out", "--json"])).out, None);
        assert_eq!(parse_args(args(&["https://youtu.be/a", "--json"])).links, ["https://youtu.be/a", "--json"]);
    }

    #[test]
    fn a_missing_or_foreign_link_stops_before_anything_is_fetched() {
        let data = tempfile::tempdir().unwrap();
        for (items, expected) in [
            (args(&["--json", "--lang", "pl"]), "Wklej link do YouTube."),
            (args(&["--json", "--", "  "]), "Paste a YouTube link."),
            (args(&["--json", "--", "https://example.com/watch?v=a"]), "This is not a YouTube link."),
            (args(&["--json", "--", "--exec", "calc"]), "This is not a YouTube link."),
        ] {
            let mut output = Vec::new();
            assert_eq!(run(items, &mut output, data.path()), 1);
            assert_eq!(lines(&output), vec![json!({ "error": expected })]);
        }
        assert_eq!(std::fs::read_dir(data.path()).unwrap().count(), 0);
    }

    #[test]
    fn tool_progress_reads_as_megabytes() {
        let text = Text::for_tag("en");
        assert_eq!(tool_step(&text, tools::Stage::Fetching(tools::Tool::Ffmpeg, 45_000_000, Some(90_000_000))), (0.5, "Downloading ffmpeg: 45.0 of 90.0 MB".into()));
        assert_eq!(tool_step(&text, tools::Stage::Fetching(tools::Tool::Deno, 1_500_000, None)).1, "Downloading Deno: 1.5 MB");
        assert_eq!(tool_step(&text, tools::Stage::Unpacking(tools::Tool::Deno)).1, "Unpacking Deno");
    }

    /// Fetches the tools and one video for real. Run with
    /// `WINDOWCRAFT_LIVE_YOUTUBE=<link> cargo test -p youtube-downloader live -- --ignored --nocapture`.
    #[test]
    #[ignore = "downloads about 160 MB of tools and a video"]
    fn live_download_has_no_metadata() {
        let link = std::env::var("WINDOWCRAFT_LIVE_YOUTUBE").expect("WINDOWCRAFT_LIVE_YOUTUBE");
        let data = std::env::var_os("WINDOWCRAFT_LIVE_DATA").map_or_else(|| std::env::temp_dir().join("wc-youtube-live"), PathBuf::from);
        let folder = tempfile::tempdir().unwrap();
        for format in ["mp3", "mp4"] {
            let mut output = Vec::new();
            let out = folder.path().display().to_string();
            let code = run(args(&["--json", "--to", format, "--out", &out, "--", &link]), &mut output, &data);
            let text = String::from_utf8_lossy(&output);
            println!("{}", text.lines().last().unwrap_or_default());
            assert_eq!(code, 0, "{text}");
        }
        assert!(!data.join("staging").exists());
        let ffprobe = data.join(r"tools\ffmpeg\ffprobe.exe");
        let id = link.rsplit(['=', '/']).next().unwrap_or_default();
        for entry in std::fs::read_dir(folder.path()).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(id.is_empty() || !name.contains(id), "the video id is in the file name {name}");
            let probe = std::process::Command::new(&ffprobe)
                .args(["-v", "error", "-show_entries", "format_tags:stream_tags", "-of", "default"])
                .arg(&path)
                .output()
                .unwrap();
            let probe = String::from_utf8_lossy(&probe.stdout).into_owned();
            println!("{name} -> {probe:?}");
            // The Xing/LAME header of a VBR MP3 names its encoder; bitexact
            // reduces that to "Lavf lame" without a version. ffprobe also
            // lists the fields every MP4 needs as tags.
            const STRUCTURE: [&str; 6] = [
                "TAG:major_brand=",
                "TAG:minor_version=",
                "TAG:compatible_brands=",
                "TAG:language=",
                "TAG:handler_name=VideoHandler",
                "TAG:handler_name=SoundHandler",
            ];
            let tags: Vec<&str> = probe
                .lines()
                .filter(|line| line.starts_with("TAG:"))
                .filter(|line| !(line.starts_with("TAG:encoder=") && !line.bytes().any(|byte| byte.is_ascii_digit())))
                .filter(|line| !STRUCTURE.iter().any(|field| line.starts_with(field)))
                .filter(|line| *line != "TAG:handler_name=")
                .collect();
            assert!(tags.is_empty(), "tags left in {name}: {tags:?}");
        }
    }
}
