<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/ga300lab-logo-dark-bg.svg">
    <img src="brand/ga300lab-logo-light-bg.svg" alt="GA300Lab" width="420">
  </picture>
</p>

# GA300Lab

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
| Start/stop video recording, recording status | implemented, to be confirmed on the camera |
| Photo capture | implemented, to be confirmed on the camera |
| Camera clock sync | implemented |
| File list, photo download | implemented |
| Video download (FTP), live view (RTSP) | planned |
| Phone GPS track → GPX / geotagged media | planned |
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

The default camera address is `192.168.1.1`; change it with `--host` or the
`GA300_HOST` variable.

### Language

Messages are in English or Italian. The language comes from `--lang en|it`,
then `GA300_LANG`, then the system locale (`LANG`); the default is English.

## Project layout

| Path | Contents |
|---|---|
| `crates/icatch-ptpip` | Library: PTP/IP client for iCatch-based cameras. May work with other cameras of the same family |
| `crates/ga300-cli` | The `ga300` command |
| `app/` | Cross-platform app (Tauri v2 + React) |
| `docs/protocol.md` | What is known about the camera's protocol |
| `brand/` | Logo and icon (SVG/PNG); `make_logo.py` regenerates them |

## Releases

Pushing a tag such as `v0.1.0` publishes a GitHub release with the `ga300`
command for Linux (x86_64, ARM64), macOS (Apple Silicon, Intel) and Windows.

## License

[GNU Affero General Public License v3.0 or later](LICENSE).
