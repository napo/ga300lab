// SPDX-License-Identifier: AGPL-3.0-or-later
// Simulated GA300 for trying the app without a camera. Values come from a
// real GA300 (firmware V3.1.2.1-A).

import type { Backend, DeleteResult, FileProgress, MergeDone, RemoteFile, Setting, SettingValue, Status } from "./api";
import { MODE } from "./api";

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

function initialSettings(): Setting[] {
  const e = (code: number, current: SettingValue, options: SettingValue[]): Setting => ({
    code,
    writable: true,
    current,
    options,
    range: null,
  });
  return [
    e(0xd605, "1920x1080 60", [
      "3840x2160 60", "3840x2160 30", "2704x1520 60", "2704x1520 30", "1920x1080 120",
      "1920x1080 60", "1920x1080 30", "1280x720 240", "1280x720 120", "1280x720 60",
    ]),
    e(0x5003, "5664x4248", [
      "5664x4248", "5120x3840", "4640x3480", "4320x3240", "3648x2736", "3264x2448", "2592x1944", "1600x1200",
    ]),
    e(0xd724, 0, [0, 1]),
    e(0x5005, 1, [1, 2, 3, 4, 5]),
    e(0x500f, 0, [0, 100, 200, 400, 800, 1600, 3200]),
    e(0xd723, 0, [2147483650, 2147483649, 0, 1, 2]),
    e(0xd727, 0, [0, 1]),
    e(0xd725, 0, [0, 60, 180, 300]),
    e(0xd726, 0, [0, 2, 4, 6, 10, 15]),
    e(0xd615, 0, [0, 1]),
    e(0x5012, 0, [0, 2000, 5000, 10000]),
    e(0x5018, 1, [1, 2, 5, 6, 7]),
    e(0x501b, 0, [0, 1, 3, 5, 10, 30, 60]),
    e(0x501a, 65535, [65535, 5, 10, 15, 20, 30, 60]),
    e(0xd606, 1, [2, 0, 1]),
    e(0xd607, 3, [1, 2, 3]),
    e(0xd720, 60, [0, 60, 180, 300]),
  ];
}

export function createDemoCamera(): Backend {
  let mode: number = MODE.VIDEO_IDLE;
  let free = 10_787_225_600;
  const max = 31_295_799_296;
  let settings = initialSettings();
  let lost: ((reason: string) => void) | null = null;

  const status = (): Status => ({
    mode,
    recording: mode === MODE.RECORDING,
    battery: 66,
    freeBytes: free,
    maxBytes: max,
  });

  // While "recording", the card fills up at roughly 4K60 rates.
  setInterval(() => {
    if (mode === MODE.RECORDING) free = Math.max(0, free - 15_000_000);
  }, 1000);

  const files: RemoteFile[] = [
    { name: "VID_0004.MP4", path: "/VIDEO/VID_0004.MP4", size: 812_000_000, date: "Dec 12 17:40", kind: "video" },
    { name: "IMG_0003.JPG", path: "/JPG/IMG_0003.JPG", size: 6_100_000, date: "Dec 12 17:36", kind: "photo" },
    { name: "VID_0002.MP4", path: "/VIDEO/VID_0002.MP4", size: 2_400_000_000, date: "Dec 8 09:12", kind: "video" },
    { name: "IMG_0001.JPG", path: "/JPG/IMG_0001.JPG", size: 5_900_000, date: "Dec 5 21:19", kind: "photo" },
  ];
  let onProgress: ((p: FileProgress) => void) | null = null;
  let cancelled = false;

  return {
    demo: true,
    async ffmpegStatus() {
      return { available: false, version: null };
    },
    async localVideos() {
      return [];
    },
    async mergeStart() {
      throw new Error("Joining videos needs the desktop app with ffmpeg.");
    },
    async mergeCancel() {},
    async onMergeProgress() {
      return () => {};
    },
    async onMergeDone(_cb: (d: MergeDone) => void) {
      return () => {};
    },
    async localFiles() {
      return [];
    },
    async filesDelete(paths): Promise<DeleteResult[]> {
      await wait(400);
      for (const p of paths) {
        const i = files.findIndex((f) => f.path === p);
        if (i >= 0) files.splice(i, 1);
      }
      return paths.map((path) => ({ path, error: null }));
    },
    async filesList() {
      await wait(300);
      return files;
    },
    async fileDownload(path) {
      const f = files.find((x) => x.path === path);
      if (!f) throw new Error("no such file");
      cancelled = false;
      for (let i = 1; i <= 10; i++) {
        await wait(150);
        if (cancelled) throw new Error("cancelled");
        onProgress?.({ path, done: (f.size * i) / 10, total: f.size });
      }
      return `~/Downloads/GA300Lab/files/${f.name}`;
    },
    async fileCancel() {
      cancelled = true;
    },
    async onFileProgress(cb) {
      onProgress = cb;
      return () => {
        onProgress = null;
      };
    },
    async connect() {
      await wait(400);
      return { model: "GA300", firmware: "V3.1.2.1-A (demo)", clock: null };
    },
    async liveStart() {
      throw new Error("The live view needs a real camera.");
    },
    async liveStop() {},
    async onLiveEnded() {
      return () => {};
    },
    async disconnect() {
      lost = null;
    },
    async status() {
      await wait(60);
      return status();
    },
    async recStart() {
      await wait(250);
      mode = MODE.RECORDING;
      return mode;
    },
    async recStop() {
      await wait(250);
      mode = MODE.VIDEO_IDLE;
      return mode;
    },
    async setMode(target) {
      if (mode === MODE.RECORDING) throw new Error("recording in progress");
      await wait(150);
      mode = target === "photo" ? MODE.PHOTO : MODE.VIDEO_IDLE;
      return mode;
    },
    async capture() {
      if (mode === MODE.RECORDING) throw new Error("recording in progress");
      mode = MODE.PHOTO;
      await wait(500);
      free -= 6_000_000;
    },
    async settings() {
      await wait(200);
      return settings.map((s) => ({ ...s }));
    },
    async setSetting(code, value) {
      await wait(120);
      settings = settings.map((s) => (s.code === code ? { ...s, current: value } : s));
      return value;
    },
    async subscribe(_onEvent, onLost) {
      lost = onLost;
      return () => {
        lost = null;
      };
    },
  };
  // `lost` is kept for symmetry with the real backend; the demo never drops.
  void lost;
}
