<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/ga300lab-logo-dark-bg.svg">
    <img src="brand/ga300lab-logo-light-bg.svg" alt="GA300Lab" width="420">
  </picture>
</p>

# GA300Lab

**Website:** https://napo.github.io/ga300lab/

[![CI](https://github.com/napo/ga300lab/actions/workflows/ci.yml/badge.svg)](https://github.com/napo/ga300lab/actions/workflows/ci.yml)

**English** · [Italiano](README.it.md)

Open-source toolkit for the **Wolfang GA300** action camera: remote control from
a computer or phone over Wi-Fi, without the vendor app. Phone GPS georeferencing
and an Android app are planned.

> GA300Lab is an independent open-source project and is not affiliated with,
> sponsored by, or endorsed by Wolfang or iCatch Technology. All trademarks
> belong to their respective owners.

## Status

Early stage, command line only. Tested against a mock camera; real-camera
reports are welcome.

| Feature | Status |
|---|---|
| Connection, camera info, all settings | works |
| Start/stop video recording, recording status | works on the real camera |
| Photo capture | works on the real camera |
| Camera clock sync | implemented |
| File list, photo download | implemented |
| Files page in the app: table, multiple selection, download (progress, cancel, resume) and delete | works on the real camera |
| File download over FTP, with resume | works on the real camera (login `anonymous`) |
| Looking for the camera on the network (`ga300 find`, button in the app) | works on the real camera |
| Join videos into one MP4 or convert them, in the desktop app (needs ffmpeg) | works with test clips; Android not supported |
| GPX matching: GPS in photos, a .gpx per video | implemented |
| Live view in the app (RTSP, H.264), `ga300 live-probe` | works on the real camera (640x360) |
| GPS recording in the app | implemented |
| App for Android, Linux, macOS, Windows (Tauri v2) | first version, see [app/](app/README.md) |

## Build

Requires [Rust](https://rustup.rs) 1.85 or later.

```bash
cargo build --release
./target/release/ga300 --help
```

## Usage

Connect your computer to the camera's Wi-Fi, then:

```bash
ga300 info            # what the camera supports
ga300 props           # every setting with its allowed values
ga300 sync-time       # set the camera clock to the computer's time
ga300 rec-start       # start recording
ga300 mode            # "17 video (RECORDING)" while recording
ga300 rec-stop
ga300 set 0xd605 "1920x1080 30"   # video resolution / frame rate
ga300 events 120      # print events while you press buttons
```

### Files and GPS

```bash
ga300 files                         # files on the card
ga300 fetch videos --out ~/GA300    # download (resumes interrupted downloads)
ga300 geotag track.gpx ~/GA300 --tz +01:00 --out ~/GA300/geo
```

`geotag` needs no camera. It reads the capture time of each photo (EXIF) and
video (MP4 header), converts the camera clock to UTC (`--tz`, default: this
computer's time zone; `--shift` corrects a clock that is off by some seconds),
and writes into `--out`:

- each photo, copied, with GPS coordinates in its EXIF;
- for each video, a `.gpx` with the path followed during the recording.

Originals are never modified. `--dry-run` shows the matches without writing.
Any GPX with timestamps works, e.g. from a phone tracking app.

The default camera address is `192.168.1.1`; change it with `--host` or the
`GA300_HOST` variable.

### Language

Messages are in English or Italian. The language comes from `--lang en|it`,
then `GA300_LANG`, then the system locale (`LANG`); the default is English.

## Project layout

| Path | Contents |
|---|---|
| `crates/icatch-ptpip` | Library: PTP/IP client for iCatch-based cameras. May work with other cameras of the same family |
| `crates/ga300-geo` | Library: GPX tracks, capture times, geotagging, position of any video frame |
| `crates/ga300-cli` | The `ga300` command |
| `app/` | Cross-platform app (Tauri v2 + React) |
| `docs/protocol.md` | What is known about the camera's protocol |
| `brand/` | Logo and icon (SVG/PNG); `make_logo.py` regenerates them |

## Releases and updates

Download the apps and the `ga300` command from the
[releases](https://github.com/napo/ga300lab/releases): Windows, macOS, Linux,
Android, and an experimental unsigned build for iPhone/iPad. The installed
apps tell you when a new version is out and update themselves. What changed:
[CHANGELOG.md](CHANGELOG.md). How releases are made:
[docs/releases.md](docs/releases.md).

## License

[GNU Affero General Public License v3.0 or later](LICENSE).
