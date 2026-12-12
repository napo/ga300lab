import { expect, test } from "vitest";
import { checkForUpdate, compareVersions, mobileDownload, mobilePlatform } from "./updates";

test("versions", () => {
  expect(compareVersions("v0.2.0", "0.1.9")).toBe(1);
  expect(compareVersions("0.1.0", "v0.1.0")).toBe(0);
  expect(compareVersions("0.9.9", "0.10.0")).toBe(-1);
});

test("platforms", () => {
  expect(mobilePlatform("Mozilla/5.0 (Linux; Android 15)")).toBe("android");
  expect(mobilePlatform("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0)")).toBe("ios");
  expect(mobilePlatform("Mozilla/5.0 (X11; Linux x86_64)")).toBeNull();
});

const release = {
  tag_name: "v0.2.0",
  html_url: "https://github.com/napo/ga300lab/releases/tag/v0.2.0",
  assets: [
    { name: "GA300Lab_0.2.0_android-universal-debug.apk", browser_download_url: "https://x/debug.apk" },
    { name: "GA300Lab_0.2.0_android-universal.apk", browser_download_url: "https://x/signed.apk" },
  ],
};

test("Android gets the signed APK, never the debug one", () => {
  expect(mobileDownload(release, "android")).toBe("https://x/signed.apk");
  expect(mobileDownload({ ...release, assets: [release.assets[0]] }, "android")).toBe(release.html_url);
  expect(mobileDownload(release, "ios")).toBe(release.html_url);
});

test("mobile check", async () => {
  const fetchImpl = (async () => new Response(JSON.stringify(release))) as typeof fetch;
  const found = await checkForUpdate("0.1.0", { fetchImpl, app: true, platform: "android" });
  expect(found).toEqual({ kind: "mobile", version: "0.2.0", url: "https://x/signed.apk" });
  expect(await checkForUpdate("0.2.0", { fetchImpl, app: true, platform: "android" })).toBeNull();
  expect(await checkForUpdate("0.1.0", { fetchImpl, app: false, platform: "android" })).toBeNull();
});
