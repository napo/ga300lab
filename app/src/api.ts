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
