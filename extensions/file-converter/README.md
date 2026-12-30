# File converter

All conversion runs on this computer. The command line is `file-converter.exe --json --lang <tag> --to <format> -- <files...>`.

## Images and documents

| Input | Output |
| --- | --- |
| PNG, JPG, JPEG, JFIF, WebP, GIF, BMP, TIF, TIFF, ICO, CUR, TGA, QOI, PPM, PGM, PBM, PNM, PAM, HDR, EXR, DDS or FF | PNG, JPG, WebP, AVIF, BMP, TIFF, GIF, ICO, CUR, QOI, TGA, DDS, PPM, PGM, PBM, PAM, HDR, EXR, FF, SVG or PDF |
| SVG | PNG, JPG, WebP, AVIF, BMP, TIFF, GIF, ICO, CUR, QOI, TGA, DDS, PPM, PGM, PBM, PAM, HDR, EXR, FF or PDF |
| PDF | PNG, JPG, WebP, AVIF, BMP, TIFF, GIF, ICO, CUR, QOI, TGA, DDS, PPM, PGM, PBM, PAM, HDR, EXR, FF or TXT |
| Markdown | HTML or TXT |
| TXT | HTML |

PDF export creates a single page for each picture. A multi-page PDF becomes a new folder of numbered images. TXT extracts embedded text from PDFs. Scanned pages need OCR, which the converter does not perform.

SVG export traces shapes as vector paths. It works best for logos and illustrations. Photos, gradients and partial transparency can lose detail. The converter traces up to 1,536 pixels per side and keeps the original canvas size. SVG files have a 16 MiB limit. SVG input renders at its declared size without loading linked files.

JPG and PDF place transparent pixels on white. WebP is lossless. ICO and CUR fit within 256 pixels per side. The cursor hotspot is at the top left. The converter reads the first frame of an animated GIF for still formats and refuses to discard frames for WebP. DDS supports single textures.

## Audio and video

| Input | Output |
| --- | --- |
| MP3, FLAC, WAV, AIF, AIFF, M4A, AAC, OGG, OGA, CAF, MKA or a supported audio track in a video | MP3, WAV, FLAC, AIFF, AU or CAF |
| MP4, M4V, MOV, M4A, MKV, MKA, WebM or 3GP with AAC or ALAC | M4A |
| WebM, MKV, MKA, MP4, M4A or MOV with an Opus track | Opus |
| MP4, M4V, MOV, MKV, WebM or 3GP | MP4, MOV, MKV or WebM |

Choosing WAV for an MP3 decodes the sound into uncompressed audio. It cannot restore information lost during MP3 compression. MP3 encoding uses LAME at V0 and folds surround sound to stereo. FLAC keeps up to 24 bits.

Video, M4A and Opus copy compatible streams without re-encoding. A filename alone cannot identify the codecs inside. An incompatible track can prevent conversion. WebM output omits subtitles.

## Data

JSON, JSONL, NDJSON, YAML, YML, TOML, CSV and TSV can be saved as JSON, JSONL or YAML. For TOML output, use a JSON or YAML object without null values. CSV and TSV need a list of flat records with unique column names. Table input keeps each field as text. JSONL writes one record per line.

## Command line

```
file-converter.exe --json --lang pl --to mp3 -- song.flac
```

`--to` takes the lowercase output format, such as `pdf`, `mp3` or `tiff`. With `--json` the program prints one JSON object per line, as WindowCraft expects; without it, plain lines.

## License

The code is MIT. MP3 files are written by LAME (https://lame.sourceforge.io), which is LGPL 2.0 or later and is linked into the exe through the `mp3lame-encoder` crate. Its source is on that site, and the rest of this extension can be rebuilt from this repository, so LAME can be swapped for another build.
