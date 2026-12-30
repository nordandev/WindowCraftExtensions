# WindowCraftExtensions

Extensions for [WindowCraft](https://github.com/nordandev/WindowCraft). Each extension is a separate Windows program written in Rust, built here and published as a GitHub release of this repository.

WindowCraft 1.5.0 reads [index.json](index.json) from this repository, lists the extensions on its Extensions page, and installs the one you pick after checking its SHA-256.

| Extension | What it does |
| --- | --- |
| [file-converter](extensions/file-converter) | Converts pictures, sound, video and data files: PNG, JPG, AVIF, MP3, FLAC, MP4, MKV, JSON, CSV and more |
| [metadata-stripper](extensions/metadata-stripper) | Removes GPS location, camera data, dates and other metadata from photos, audio and video |

## How WindowCraft runs an extension

The `ui` block of `extension.json` adds a button to the extension's row. The button opens a file picker, and WindowCraft then runs:

```
<entry> --json --lang <tag> -- <file>...
```

The extension prints one JSON object per line: `{"progress": 0.5, "step": "1 / 2: photo.jpg"}` while it works, then `{"summary": "..."}` with exit code 0, or `{"error": "..."}` with exit code 1. `<tag>` is the app language (en, pl, de, fr, es, it, pt-BR or uk).

An extension that does one of several things, such as a converter and its target format, can add `choices` to the `ui` block. WindowCraft 1.5.1 and newer show them as a list next to the button and pass the chosen value as `--to <value>` before `--`. Each option can have its own `patterns` for the file picker. Set `min_app` to 1.5.1 for such an extension.

Put up to 40 choices in `ui.choices.options`. If you need more, put up to 40 others in `ui.choices.additional`. Each value must be unique across both lists. Older clients that do not recognize `additional` read only the first list.

An extension that works on a web page instead of files has `link` in place of `dialog`, `files` and `patterns`: a placeholder for the empty field and the `hosts` it accepts. WindowCraft 1.6.0 and newer show a field for the link and a folder to save into, which is the Downloads folder until the user picks another. The button stays off until the link points to one of the hosts or a subdomain of one, and the extension runs as:

```
<entry> --json --lang <tag> [--to <value>] --out <folder> -- <link>
```

Set `min_app` to 1.6.0 for such an extension. Older versions of WindowCraft leave it out of their list.

An extension can keep what it fetches or writes for itself in a `data` folder next to its exe. WindowCraft 1.6.0 and newer keep that folder when they update the extension, and uninstalling the extension deletes it.

## Adding an extension

You need Rust and Node 20 or newer.

1. Copy `template/` to `extensions/<id>/`. The id uses lowercase letters, digits and hyphens.
2. Set the name in `Cargo.toml` and fill in `extension.json`.
3. Build with `cargo build --release -p <id>`.
4. Run `node scripts/build-index.mjs` to check the manifest and update `index.json`.
5. Commit, including `Cargo.lock`, and open a pull request.

## Releasing

1. Raise the version in `Cargo.toml` and `extension.json`, run the script again and commit.
2. Push the tag `<id>-v<version>`. The release workflow builds the x64 and ARM64 exe files and prints their SHA-256.
3. Add those links and hashes under `downloads` in `extension.json`, run the script and commit.

The rules for every manifest field are in [schema/extension.schema.json](schema/extension.schema.json).

## License

MIT, see [LICENSE](LICENSE). An extension can name its own license in its manifest.
