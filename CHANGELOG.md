# Changelog

What changed in each version of GA300Lab, newest first.

GA300Lab is an independent open-source toolkit for the Wolfang GA300 action camera: remote control from phone or computer, file download and GPS georeferencing. Download it from the [releases](https://github.com/napo/ga300lab/releases).

Version numbers: the middle number changes when something new arrives, the last one for fixes. The installed apps tell you when a new version is out.

Notes in Italian and English for each version are in [docs/releases](docs/releases).

## 0.2.0 — 2026-12-12

You can now **see what the camera sees**, **manage the files on the card** from the app and **join videos**. This version also fixes FTP, which did not work with the real camera.

#### New

- **Live view.** The camera's picture on the Remote page, above the record button, and in a "Live" tab. It starts only when you press Start and can be hidden: with the picture visible the record button shrinks so that everything fits on one screen.
- **Files page with a table.** Photos and videos on the card with name, type, size and date, sortable by clicking the headers. Select several files and **download** them in a queue (with progress, cancel and resume of interrupted downloads) or **delete** them, always after a confirmation. Files already downloaded are marked.
- **Join videos** (desktop app, needs `ffmpeg`). Pick the downloaded files, the order and the format: MP4 without re-encoding, or conversion to H.264, H.264 720p, H.265 or WebM. Not available on Android.
- **Finding the camera.** The "Look for the camera" button and the `ga300 find` command look for its address on the network instead of assuming it.
- **`ga300` command**: new `live-probe` to try the video stream.

#### Fixes

- **FTP with the real camera.** The login is `anonymous`, commands are sent in a single packet and the file list is read with `CWD` and `LIST` (the camera refuses `LIST` with options). Before, listing and downloading files did not work.
- `ga300 capture` now changes mode and shoots in the same session, like the app: before, it could freeze the camera.
- `ga300 find` recognises the camera by its FTP banner and does not take over the control session.
- Hidden folders on the card (such as the `.Trash-1000` bin) no longer show up among the files.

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
