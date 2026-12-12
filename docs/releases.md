# Versions, releases and updates

GA300Lab follows the same release process as
[VolleyReport](https://github.com/napo/volleyreportxls): one version for the
whole project, a git tag per release, and installed apps that update themselves.

## Version

- **Single source**: `version` in `app/package.json` (semver `X.Y.Z`). The app
  shows it on the About page (injected at build time as `__APP_VERSION__`), and
  `ga300 --version` prints it.
- The same version is repeated where tools read it: `app/package-lock.json`,
  `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml`, the root
  `Cargo.toml` (`[workspace.package]`, used by the library and the CLI) and both
  `Cargo.lock` files. `scripts/version-files.mjs` lists all of them.
- `node scripts/bump-version.mjs <patch|minor|major|X.Y.Z>` updates every copy
  and writes `CHANGELOG.md` again.
- `node scripts/check-version.mjs [tag]` fails if the copies differ or if the
  tag does not match. CI runs it on every push; the release workflow runs it
  with the tag.

## How to release

A release is published only when the maintainer decides.

1. Write the notes in `docs/releases/vX.Y.Z.md`: Italian first, then an
   `## English` part. `CHANGELOG.md` is built from the English part, and the
   GitHub release shows the whole file. The bump stops if the notes are missing.
2. Choose `patch` (fixes), `minor` (new features) or `major` (incompatible
   changes), then:
   ```bash
   node scripts/bump-version.mjs minor      # or patch / major / X.Y.Z; writes CHANGELOG.md too
   git add -A && git commit -m "Release vX.Y.Z"
   git tag -a vX.Y.Z -m "GA300Lab vX.Y.Z"
   git push origin main --follow-tags
   ```
3. The tag starts **Release** (`.github/workflows/release.yml`), which builds
   everything and publishes the GitHub release `vX.Y.Z` with the packages, the
   signatures and `latest.json`.

To try the builds without releasing: *Actions → Release → Run workflow*. The
packages stay as workflow artifacts and no release is created.

## Packages

| Platform | File | Notes |
|---|---|---|
| Windows x64 | `GA300Lab_X.Y.Z_x64-setup.exe`, `GA300Lab_X.Y.Z_x64_en-US.msi` | not code-signed: SmartScreen may warn on first launch (*More info → Run anyway*) |
| macOS Apple Silicon | `GA300Lab_X.Y.Z_aarch64.dmg` | ad hoc signature: first launch with right click → *Open* |
| macOS Intel | `GA300Lab_X.Y.Z_x64.dmg` | as above |
| Linux x64 | `GA300Lab_X.Y.Z_amd64.AppImage`, `.deb`, `.rpm` | AppImage: `chmod +x` and run |
| Android | `GA300Lab_X.Y.Z_android-universal.apk` (signed) or `…-debug.apk` | arm64, armv7, x86_64; allow installs from unknown sources |
| iPhone / iPad | `GA300Lab_X.Y.Z_iOS-unsigned.ipa` | experimental, for sideloading (AltStore, Sideloadly); the release goes out without it if its build fails |
| `ga300` command | `ga300_X.Y.Z_<target>.tar.gz` / `.zip` | Linux x86_64 and ARM64, macOS Apple Silicon and Intel, Windows x64 |

Every pull request also builds a debug APK (workflow **Android**), to try
changes on a phone before a release.

## Automatic updates

At start the installed app checks whether a newer version exists and shows a
notice: *Update now* or *Later*. The check can be turned off on the About page.
Only the latest version number is asked to GitHub. On the camera's Wi-Fi there
is no internet: the check fails silently and runs again at the next start.

- **Windows, macOS, Linux** (AppImage, .deb, .rpm): `tauri-plugin-updater`. The
  app reads `https://github.com/napo/ga300lab/releases/latest/download/latest.json`,
  downloads the package for its platform, verifies its signature with the public
  key in `tauri.conf.json`, installs it and restarts.
- **Android**: the plugin does not exist on mobile. The app reads the latest
  release from the GitHub API and, if it is newer, opens the signed APK in the
  browser. Only an APK signed with the same key can update the installed app.
- **iOS**: the notice opens the release page.

## Signing keys (one-time setup)

Two keys, created by the maintainer and never committed:

| Key | Used for | GitHub secrets |
|---|---|---|
| Updater key | signatures checked by desktop updates | `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` |
| Android keystore | an APK that can update itself | `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` |

`scripts/setup-signing.sh` creates both in `~/.tauri-keys/`, uploads the
secrets with `gh`, and writes the public updater key into
`app/src-tauri/tauri.conf.json` (commit that change). It needs Node, a JDK
(`keytool`) and `gh` logged in as an admin of the repository.

**Keep a safe copy of `~/.tauri-keys`.** Without these keys the installed apps
can no longer update themselves and must be reinstalled by hand.

Without the keys everything still builds: desktop packages are published
without update files (no `latest.json`), and Android gets only the debug APK.

## Icons

`app/src-tauri/app-icon.png` is the source (from `brand/`). The icons in
`app/src-tauri/icons/` are generated with `npx tauri icon src-tauri/app-icon.png`
(from `app/`). The Android and iOS projects in `app/src-tauri/gen/` are created
in CI by `tauri android|ios init`, which writes Tauri's default icons: the
workflows run `tauri icon` again right after, and the Android ones check that
the launcher icon is the logo.
