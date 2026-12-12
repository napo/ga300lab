# GA300Lab app

Cross-platform app (Android, Linux, macOS, Windows; iOS possible) built with
[Tauri v2](https://v2.tauri.app), React and TypeScript. The backend uses the
`icatch-ptpip` crate from this repository. UI in English and Italian.

<p>
  <img src="../docs/screenshots/app-remote-recording.png" alt="Remote while recording" width="260">
  <img src="../docs/screenshots/app-settings.png" alt="Camera settings" width="260">
</p>

## Features

- Remote: start/stop recording with a big button (a second tap is needed to
  stop, to avoid accidental stops), recording timer, photo mode.
- Alarm (red screen, vibration, beep) if recording stops without you asking,
  or if the connection is lost while recording.
- Battery and free space on the card, with low-level warnings.
- Camera clock set to the device time on connect (optional).
- All camera settings, with readable labels.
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

Requires Android Studio (SDK, NDK) and the Rust Android targets
(`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android`).

```bash
npm run tauri android init     # once: creates src-tauri/gen/android
npm run tauri android dev      # on a connected phone or emulator
npm run tauri android build --apk
```

**Known issue to check:** the camera's Wi-Fi has no internet. Some Android
phones then keep sending traffic over mobile data, and the app cannot reach
`192.168.1.1`. If connecting fails, turn off mobile data, or accept "stay
connected" when Android asks. A proper fix (binding the app to the camera's
Wi-Fi) will follow if needed.

### Desktop builds

```bash
npm run tauri build
```
