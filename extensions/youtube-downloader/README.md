# YouTube downloader

Saves one YouTube video as MP4, or only its sound as MP3. It takes links to youtube.com, www.youtube.com, m.youtube.com, music.youtube.com, youtu.be and youtube-nocookie.com, and downloads one video even when the link points into a playlist.

MP4 is video with sound, H.264 and AAC when YouTube has them, so the file plays in the Windows Photos app and on phones. MP3 is the best sound track converted at LAME V0.

The download itself is done by [yt-dlp](https://github.com/yt-dlp/yt-dlp), which needs [ffmpeg](https://github.com/yt-dlp/FFmpeg-Builds) to merge video and sound and [Deno](https://github.com/denoland/deno) to read YouTube's player. The exe carries none of them. The first download fetches the three from their GitHub releases, about 150 MB, checks each file against the SHA-256 GitHub lists for it, and keeps them in a `data` folder next to the exe, about 300 MB once unpacked. A new yt-dlp is looked for once a day, because YouTube changes often and an old yt-dlp stops working; when GitHub cannot be reached, the copy that is there is used. Downloads go through the `curl.exe` of Windows and unpacking through its `tar.exe`.

## Privacy

yt-dlp runs without an account, cookies, a cache, a browser profile or config files. It writes no info JSON, description, thumbnail, subtitles or comments, and embeds nothing. Only YouTube and GitHub are contacted.

The file is named after the video's title. The video id is left out, because it is the link. The parts are downloaded into `data\staging`, the finished file is cleaned there with the code of the [metadata stripper](../metadata-stripper), and only then moved into the chosen folder, so an uncleaned copy never lands there. YouTube writes its name and a date into the track names of an MP4; those are blanked too. A name that is taken gets " (2)". yt-dlp's temporary files and Deno's cache are kept in the staging folder too. It is emptied after every download. A cancelled download leaves its parts there until the next download starts, which empties it first; uninstalling the extension deletes it.

When WindowCraft cancels the download, yt-dlp, ffmpeg, Deno and curl end with the extension, because it runs them in a job that Windows ends together with it.

## Command line

```
youtube-downloader.exe --json --lang pl --to mp3 --out "C:\Users\Name\Downloads" -- https://youtu.be/jNQXAC9IVRw
```

`--to` is `mp4` (the default) or `mp3`. `--out` is the folder to save into; without it the file goes into the current folder. With `--json` the program prints one JSON object per line, as WindowCraft expects; without it, plain lines.

## License

The code is MIT. yt-dlp is released under the Unlicense, ffmpeg in this build under the GPL and Deno under MIT. None of them is part of this exe; they are downloaded from their own projects.

Made by Nordan
