// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Update check of the installed app (same logic as VolleyReport).
 * - Windows, macOS, Linux: Tauri updater. It reads latest.json of the latest
 *   GitHub release, verifies the package signature, and installs only after
 *   the user confirms; then the app restarts.
 * - Android / iOS: the updater does not exist on mobile. The latest release is
 *   read from the GitHub API and, if newer, the notice opens the signed APK
 *   (or the release page) in the system browser.
 * Only the version number is requested from GitHub.
 */
import { isTauri } from "./api";
import { RELEASES_API } from "./version";

const SETTING = "ga300lab.update-checks";
const LAST_VERSION = "ga300lab.last-version";

export function mobilePlatform(userAgent = globalThis.navigator?.userAgent ?? ""): "android" | "ios" | null {
  if (/Android/i.test(userAgent)) return "android";
  if (/iPhone|iPad|iPod/i.test(userAgent)) return "ios";
  return null;
}

/** Numeric comparison of dotted versions, "v" ignored: compareVersions("v0.2.0", "0.1.9") === 1. */
export function compareVersions(a: string, b: string): number {
  const parts = (v: string) => v.replace(/^v/i, "").split(/[.-]/).map((p) => Number.parseInt(p, 10) || 0);
  const x = parts(a);
  const y = parts(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0) ? 1 : -1;
  }
  return 0;
}

export interface ReleaseAsset {
  readonly name: string;
  readonly browser_download_url: string;
}

export interface Release {
  readonly tag_name: string;
  readonly html_url: string;
  readonly assets?: readonly ReleaseAsset[];
}

/** Android: the signed release APK. The debug APK has another key and cannot update the app. */
export function mobileDownload(release: Release, platform: "android" | "ios"): string {
  if (platform === "android") {
    const apk = release.assets?.find((a) => /android-universal\.apk$/.test(a.name));
    if (apk) return apk.browser_download_url;
  }
  return release.html_url;
}

export function updateChecksEnabled(): boolean {
  try {
    return globalThis.localStorage?.getItem(SETTING) !== "off";
  } catch {
    return true;
  }
}

export function setUpdateChecksEnabled(enabled: boolean) {
  try {
    globalThis.localStorage?.setItem(SETTING, enabled ? "on" : "off");
  } catch {
    /* not saved: enabled again at the next start */
  }
}

/** Version of the previous start (null the first time); stores the current one. */
export function swapLastVersion(current: string): string | null {
  try {
    const previous = globalThis.localStorage?.getItem(LAST_VERSION) ?? null;
    globalThis.localStorage?.setItem(LAST_VERSION, current);
    return previous;
  } catch {
    return null;
  }
}

export async function fetchLatestRelease(fetchImpl: typeof fetch = globalThis.fetch): Promise<Release | null> {
  const r = await fetchImpl(RELEASES_API, { headers: { Accept: "application/vnd.github+json" } });
  return r.ok ? ((await r.json()) as Release) : null;
}

type DesktopUpdate = NonNullable<Awaited<ReturnType<typeof import("@tauri-apps/plugin-updater").check>>>;

export type UpdateInfo =
  | { readonly kind: "desktop"; readonly version: string; readonly update: DesktopUpdate }
  | { readonly kind: "mobile"; readonly version: string; readonly url: string };

/** A newer version, or null (none, browser, offline). */
export async function checkForUpdate(
  current: string,
  { fetchImpl = globalThis.fetch, app = isTauri, platform = mobilePlatform() } = {},
): Promise<UpdateInfo | null> {
  if (!app) return null;
  if (!platform) {
    const { check } = await import("@tauri-apps/plugin-updater");
    const update = await check();
    return update ? { kind: "desktop", version: update.version, update } : null;
  }
  const release = await fetchLatestRelease(fetchImpl);
  if (!release || compareVersions(release.tag_name, current) <= 0) return null;
  return { kind: "mobile", version: release.tag_name.replace(/^v/i, ""), url: mobileDownload(release, platform) };
}

/** Desktop: download, install (already confirmed by the user) and restart. Progress 0..1, or null if unknown. */
export async function installUpdate(info: Extract<UpdateInfo, { kind: "desktop" }>, onProgress: (p: number | null) => void) {
  let total = 0;
  let received = 0;
  await info.update.downloadAndInstall((event) => {
    if (event.event === "Started") total = event.data.contentLength ?? 0;
    if (event.event === "Progress") {
      received += event.data.chunkLength;
      onProgress(total ? received / total : null);
    }
    if (event.event === "Finished") onProgress(1);
  });
  const { relaunch } = await import("@tauri-apps/plugin-process");
  await relaunch();
}

/** Opens a link in the system browser (installed app) or a new tab (browser). */
export async function openExternal(url: string) {
  if (isTauri) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener");
  }
}
