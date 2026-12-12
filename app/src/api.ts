// SPDX-License-Identifier: AGPL-3.0-or-later
// Bridge to the Rust backend (Tauri) or to the in-browser demo camera.

import { createDemoCamera } from "./demo";

export type SettingValue = number | string;

export interface ConnectInfo {
  model: string;
  firmware: string;
  /** Camera clock after sync, `YYYYMMDDThhmmss`, or null if not synced. */
  clock: string | null;
}

export interface Status {
  mode: number;
  recording: boolean;
  battery: number | null;
  freeBytes: number | null;
  maxBytes: number | null;
}

export interface Setting {
  code: number;
  writable: boolean;
  current: SettingValue;
  options: SettingValue[];
  range: [SettingValue, SettingValue, SettingValue] | null;
}

export interface RemoteFile {
  name: string;
  path: string;
  size: number;
  /** Date as the camera prints it, e.g. "Dec 12 17:36". */
  date: string;
  kind: "video" | "photo";
}

export interface LocalVideo {
  name: string;
  size: number;
}

export interface FfmpegStatus {
  available: boolean;
  version: string | null;
}

export interface MergeDone {
  path: string | null;
  error: string | null;
}

export interface LocalFile {
  name: string;
  size: number;
}

export interface DeleteResult {
  path: string;
  error: string | null;
}

export interface FileProgress {
  path: string;
  done: number;
  total: number;
}

export interface CameraEvent {
  code: number;
  name: string;
  params: number[];
}

export interface Backend {
  readonly demo: boolean;
  connect(host: string, localTime: string | null): Promise<ConnectInfo>;
  disconnect(): Promise<void>;
  status(): Promise<Status>;
  recStart(): Promise<number>;
  recStop(): Promise<number>;
  setMode(target: "video" | "photo"): Promise<number>;
  capture(): Promise<void>;
  settings(): Promise<Setting[]>;
  setSetting(code: number, value: SettingValue): Promise<SettingValue>;
  /** Photos and videos on the card, newest first. */
  filesList(): Promise<RemoteFile[]>;
  /** Files already downloaded (name and size), to mark them in the table. */
  localFiles(): Promise<LocalFile[]>;
  /** Deletes files from the card, one by one. Irreversible. */
  filesDelete(paths: string[]): Promise<DeleteResult[]>;
  /** Downloads one file; resolves with the saved path. */
  fileDownload(path: string): Promise<string>;
  fileCancel(): Promise<void>;
  onFileProgress(cb: (p: FileProgress) => void): Promise<() => void>;
  ffmpegStatus(): Promise<FfmpegStatus>;
  /** Videos already downloaded from the camera. */
  localVideos(): Promise<LocalVideo[]>;
  /** Joins the videos `names`, in order, converting as `preset` says. */
  mergeStart(names: string[], preset: string, output: string): Promise<void>;
  mergeCancel(): Promise<void>;
  onMergeProgress(cb: (fraction: number | null) => void): Promise<() => void>;
  onMergeDone(cb: (d: MergeDone) => void): Promise<() => void>;
  /** Starts the live view; `onFrame` gets each message (see src-tauri/src/live.rs). */
  liveStart(width: number, height: number, onFrame: (m: ArrayBuffer) => void): Promise<void>;
  liveStop(): Promise<void>;
  /** Subscribes to the end of the live view; `reason` is set if it failed. */
  onLiveEnded(cb: (reason: string | null) => void): Promise<() => void>;
  /** Subscribes to camera events and to connection loss; returns an unsubscribe function. */
  subscribe(onEvent: (e: CameraEvent) => void, onLost: (reason: string) => void): Promise<() => void>;
}

/** Camera modes (property 0xD604). */
export const MODE = { VIDEO_IDLE: 1, PHOTO: 3, RECORDING: 17 } as const;

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function tauriBackend(): Backend {
  const core = import("@tauri-apps/api/core");
  const event = import("@tauri-apps/api/event");
  const call = async <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
    (await core).invoke<T>(cmd, args);
  return {
    demo: false,
    connect: (host, localTime) => call("connect", { host, localTime }),
    disconnect: () => call("disconnect"),
    status: () => call("status"),
    recStart: () => call("rec_start"),
    recStop: () => call("rec_stop"),
    setMode: (target) => call("set_mode", { target }),
    capture: () => call("capture"),
    settings: () => call("settings"),
    setSetting: (code, value) => call("set_setting", { code, value }),
    filesList: () => call("files_list"),
    localFiles: () => call("local_files"),
    filesDelete: (paths) => call("files_delete", { paths }),
    fileDownload: (path) => call("file_download", { path }),
    fileCancel: () => call("file_cancel"),
    async onFileProgress(cb) {
      const { listen } = await event;
      return listen<FileProgress>("file-progress", (e) => cb(e.payload));
    },
    ffmpegStatus: () => call("ffmpeg_status"),
    localVideos: () => call("local_videos"),
    mergeStart: (names, preset, output) => call("merge_start", { names, preset, output }),
    mergeCancel: () => call("merge_cancel"),
    async onMergeProgress(cb) {
      const { listen } = await event;
      return listen<{ fraction: number | null }>("merge-progress", (e) => cb(e.payload.fraction));
    },
    async onMergeDone(cb) {
      const { listen } = await event;
      return listen<MergeDone>("merge-done", (e) => cb(e.payload));
    },
    async liveStart(width, height, onFrame) {
      const { Channel } = await core;
      const ch = new Channel<ArrayBuffer>();
      ch.onmessage = onFrame;
      await call("live_start", { width, height, onFrame: ch });
    },
    liveStop: () => call("live_stop"),
    async onLiveEnded(cb) {
      const { listen } = await event;
      return listen<string | null>("live-ended", (e) => cb(e.payload));
    },
    async subscribe(onEvent, onLost) {
      const { listen } = await event;
      const un1 = await listen<CameraEvent>("camera-event", (e) => onEvent(e.payload));
      const un2 = await listen<string>("camera-disconnected", (e) => onLost(e.payload));
      return () => {
        un1();
        un2();
      };
    },
  };
}

/** Address to suggest for the camera (sends nothing). */
export async function guessHost(fallback: string): Promise<string> {
  if (!isTauri) return fallback;
  try {
    return await (await import("@tauri-apps/api/core")).invoke<string>("guess_host");
  } catch {
    return fallback;
  }
}

/** Addresses on the local network where the camera answers. */
export async function findCamera(scan: boolean): Promise<string[]> {
  return (await import("@tauri-apps/api/core")).invoke<string[]>("find_camera", { scan });
}

export function getBackend(demo: boolean): Backend {
  return demo || !isTauri ? createDemoCamera() : tauriBackend();
}

/** Local time of this device in the camera's format, `YYYYMMDDThhmmss`. */
export function localTimeString(d = new Date()): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}T${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
}

/** Turns any thrown value into a message. */
export function errorText(e: unknown): string {
  if (e instanceof Error) return e.message;
  return String(e);
}
