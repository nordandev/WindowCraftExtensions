// Made by Nordan
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Image,
    Audio,
    Video,
    Data,
}

// Keep the CLI spelling, file extension and converter in one place.
macro_rules! targets {
    ($($name:ident => $ext:literal, $family:ident;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Target { $($name,)* }

        impl Target {
            pub fn parse(value: &str) -> Option<Self> {
                match value {
                    $($ext => Some(Self::$name),)*
                    _ => None,
                }
            }

            pub fn value(self) -> &'static str {
                match self { $(Self::$name => $ext,)* }
            }

            pub fn family(self) -> Family {
                match self { $(Self::$name => Family::$family,)* }
            }
        }
    };
}

targets! {
    Png => "png", Image;
    Jpg => "jpg", Image;
    Svg => "svg", Image;
    Webp => "webp", Image;
    Bmp => "bmp", Image;
    Tiff => "tiff", Image;
    Gif => "gif", Image;
    Ico => "ico", Image;
    Cur => "cur", Image;
    Qoi => "qoi", Image;
    Avif => "avif", Image;
    Tga => "tga", Image;
    Dds => "dds", Image;
    Ppm => "ppm", Image;
    Pgm => "pgm", Image;
    Pbm => "pbm", Image;
    Pam => "pam", Image;
    Hdr => "hdr", Image;
    Exr => "exr", Image;
    Ff => "ff", Image;
    Pdf => "pdf", Image;
    Mp3 => "mp3", Audio;
    Flac => "flac", Audio;
    Wav => "wav", Audio;
    Aiff => "aiff", Audio;
    Au => "au", Audio;
    Caf => "caf", Audio;
    M4a => "m4a", Audio;
    Opus => "opus", Audio;
    Mp4 => "mp4", Video;
    Mov => "mov", Video;
    Mkv => "mkv", Video;
    Webm => "webm", Video;
    Json => "json", Data;
    Jsonl => "jsonl", Data;
    Yaml => "yaml", Data;
    Toml => "toml", Data;
    Csv => "csv", Data;
    Tsv => "tsv", Data;
    Html => "html", Data;
    Txt => "txt", Data;
}

impl Target {
    pub fn extension(self) -> &'static str {
        if self == Self::Tiff {
            "tif"
        } else {
            self.value()
        }
    }
}

pub fn output_path(source: &Path, target: Target) -> PathBuf {
    let stem = source.file_stem().map_or_else(
        || "converted".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let dir = source.parent().unwrap_or_else(|| Path::new("."));
    let mut candidate = dir.join(format!("{stem}.{}", target.extension()));
    let mut number = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({number}).{}", target.extension()));
        number += 1;
    }
    candidate
}
