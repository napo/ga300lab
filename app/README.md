# GA300Lab app

Cross-platform app (Android, Linux, macOS, Windows; iOS possible) built with
[Tauri v2](https://v2.tauri.app), React and TypeScript. The backend uses the
`icatch-ptpip` crate from this repository. UI in English and Italian.

<p>
  <img src="../docs/screenshots/app-remote-recording.png" alt="Remote while recording" width="260">
  <img src="../docs/screenshots/app-settings.png" alt="Camera settings" width="260">
  <img src="../docs/screenshots/app-gps.png" alt="GPS track" width="260">
</p>

## Features

- Remote: start/stop recording with a big button (a second tap is needed to
  stop, to avoid accidental stops), recording timer, photo mode.
- Alarm (red screen, vibration, beep) if recording stops without you asking,
  or if the connection is lost while recording.
- Battery and free space on the card, with low-level warnings.
- Camera clock set to the device time on connect (optional).
- All camera settings, with readable labels.
- GPS track from the phone, saved as GPX in `Download/GA300Lab/tracks`
  (works without the camera). Optionally starts with the recording. Points
  less accurate than 50 m are dropped; a recording interrupted by a crash is
  recovered at the next start.
- Demo mode: try the app without a camera.

## Development

Requirements: Node.js 20+, Rust 1.85+, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```bash
cd app
npm install
npm run dev            # UI only, in the browser (demo mode)
npm run tauri dev      # desktop app
npm test               # unit tests
```

### Android

**Ready-made test APK:** every pull request and every push to `main` builds a
debug APK (arm64) on GitHub. Open the "Android" workflow run, download
`ga300lab-debug-apk` from "Artifacts", unzip it and install the `.apk` on the
phone (allow installs from unknown sources). It is signed with a throwaway
debug key, so it is for testing only.

To build it yourself:

Requires Android Studio (SDK, NDK) and the Rust Android targets
(`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android`).

```bash
npm run tauri android init     # once: creates src-tauri/gen/android
npm run tauri android dev      # on a connected phone or emulator
npm run tauri android build --apk
```

**GPS in the background:** Android may pause the GPS of apps in the background
or with the screen off. For now keep the app open with the screen on while
recording a track; a background service is a possible next step.

**Known issue to check:** the camera's Wi-Fi has no internet. Some Android
phones then keep sending traffic over mobile data, and the app cannot reach
`192.168.1.1`. If connecting fails, turn off mobile data, or accept "stay
connected" when Android asks. A proper fix (binding the app to the camera's
Wi-Fi) will follow if needed.

### Desktop builds

```bash
npm run tauri build
```
