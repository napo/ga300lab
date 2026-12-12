# Changelog

What changed in each version of GA300Lab, newest first.

GA300Lab is an independent open-source toolkit for the Wolfang GA300 action camera: remote control from phone or computer, file download and GPS georeferencing. Download it from the [releases](https://github.com/napo/ga300lab/releases).

Version numbers: the middle number changes when something new arrives, the last one for fixes. The installed apps tell you when a new version is out.

Notes in Italian and English for each version are in [docs/releases](docs/releases).

## 0.1.1 — 2026-12-12

First release published with installable apps. The `v0.1.0` tag was created before the work reached `main` and has no release: 0.1.1 contains everything described for 0.1.0.

#### New

- **Apps for Android, Windows, macOS and Linux** (iPhone/iPad experimental, unsigned IPA), in English and Italian, with the GA300Lab icon on Android too.
- **Remote control over Wi-Fi**, an **alarm** if recording stops, **every camera setting**.
- **GPS track from the phone** as GPX, and the **`ga300` command** to download files and geotag photos and videos.
- **Automatic updates**: from this version the app tells you when a new one is out (on desktop it updates itself after you confirm; on Android it opens the signed APK).
- **Project website**: https://napo.github.io/ga300lab/

Not yet tried on the real camera: the list of tests is in issue #3.

## 0.1.0 — 2026-12-12

First release of GA300Lab, the open-source toolkit for the Wolfang GA300 action camera, independent of the vendor app.

#### New

- **Apps for Android, Windows, macOS and Linux** (iPhone/iPad experimental, unsigned IPA), in English and Italian.
- **Remote control over Wi-Fi**: start and stop recording with one big button (stopping needs a second tap), timer, photo mode, battery and free space on the card.
- **Alarm** with a red screen, vibration and a beep if the camera stops recording without you asking, or if the connection is lost while it records.
- **Every camera setting** with readable names: resolution, stabilisation, white balance, ISO, exposure, loop recording, timelapse and more.
- **GPS track from the phone**, saved as GPX, with or without the camera; it can start together with the recording.
- **`ga300` command** for computers: camera control, resumable file download over FTP, geotagging photos and videos with a GPX track.
- **Automatic updates**: the app tells you when a new version is out.
