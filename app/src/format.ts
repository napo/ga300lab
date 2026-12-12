// SPDX-License-Identifier: AGPL-3.0-or-later
// Human-readable labels for camera values. Value tables come from the iCatch
// SDK (see docs/protocol.md).

import type { SettingValue } from "./api";
import { hasKey, type T } from "./i18n";

export type Group = "video" | "photo" | "image" | "camera";

/** Settings shown in the UI, by group, in display order. */
export const SETTING_GROUPS: Record<Group, number[]> = {
  video: [0xd605, 0xd724, 0xd727, 0xd725, 0xd726, 0xd615],
  photo: [0x5003, 0x5012, 0x5018, 0x501b, 0x501a],
  image: [0x5005, 0x500f, 0xd723],
  camera: [0xd606, 0xd607, 0xd720],
};

export function settingName(t: T, code: number): string {
  const key = `setting.0x${code.toString(16).padStart(4, "0")}`;
  return hasKey(key) ? t(key) : `0x${code.toString(16)}`;
}

const RES_NAMES: Record<string, string> = {
  "3840x2160": "4K",
  "2704x1520": "2.7K",
  "1920x1080": "1080p",
  "1280x720": "720p",
};

/** "3840x2160 60" → "4K · 60 fps" */
export function videoSize(v: string): string {
  const [res, fps] = v.split(" ");
  const name = RES_NAMES[res] ?? res.replace("x", "×");
  return fps ? `${name} · ${fps} fps` : name;
}

/** "5664x4248" → "24 MP · 5664×4248" */
export function photoSize(v: string): string {
  const [w, h] = v.split("x").map(Number);
  if (!w || !h) return v;
  const mp = Math.round((w * h) / 1e6);
  return `${mp} MP · ${w}×${h}`;
}

/** iCatch EV encoding: bit 31 negative, bit 30 tenths, low 24 bits value. */
export function exposure(v: number): string {
  const negative = (v & 0x80000000) !== 0 || v >= 0x80000000;
  const tenths = (v & 0x40000000) !== 0;
  const n = (v & 0xffffff) / (tenths ? 10 : 1);
  if (n === 0) return "0 EV";
  return `${negative ? "−" : "+"}${n} EV`;
}

export function bytes(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)} GB`;
  if (n >= 1e6) return `${Math.round(n / 1e6)} MB`;
  return `${Math.round(n / 1e3)} kB`;
}

/** Recording timer: seconds → "1:02:03" or "02:03". */
export function duration(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const p = (x: number) => String(x).padStart(2, "0");
  return h > 0 ? `${h}:${p(m)}:${p(sec)}` : `${p(m)}:${p(sec)}`;
}

const BURST_SHOTS: Record<number, number> = { 2: 3, 3: 5, 5: 7, 4: 10, 6: 15, 7: 30 };

export function valueLabel(t: T, code: number, value: SettingValue): string {
  const n = typeof value === "number" ? value : Number(value);
  const onOff = () => (n === 0 ? t("common.off") : t("common.on"));
  switch (code) {
    case 0xd605:
      return videoSize(String(value));
    case 0x5003:
      return photoSize(String(value));
    case 0x5005:
      return n >= 1 && n <= 5 ? t(`value.wb.${n}` as never) : String(value);
    case 0x500f:
      return n === 0 ? t("common.auto") : `ISO ${n}`;
    case 0xd723:
      return exposure(n);
    case 0xd724:
    case 0xd727:
    case 0xd615:
      return onOff();
    case 0xd725:
      return n === 0 ? t("value.unlimited") : t("value.minutes", { n: n / 60 });
    case 0xd726:
      return n === 0 ? t("common.off") : `${n}×`;
    case 0x5012:
      return n === 0 ? t("common.off") : t("value.seconds", { n: n / 1000 });
    case 0x5018:
      if (n === 1) return t("common.off");
      if (n === 0) return t("value.highSpeed");
      return BURST_SHOTS[n] ? t("value.shots", { n: BURST_SHOTS[n] }) : String(value);
    case 0x501b:
      return n === 0 ? t("common.off") : t("value.seconds", { n });
    case 0x501a:
      return n === 65535 ? t("value.unlimited") : t("value.minutes", { n });
    case 0xd606:
      return n === 2 ? t("common.auto") : n === 0 ? "50 Hz" : n === 1 ? "60 Hz" : String(value);
    case 0xd607:
      return n >= 1 && n <= 3 ? t(`value.date.${n}` as never) : String(value);
    case 0xd720:
      return n === 0 ? t("common.off") : n % 60 === 0 ? t("value.minutes", { n: n / 60 }) : t("value.seconds", { n });
    default:
      return String(value);
  }
}

const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/**
 * Sort key for the date text of the camera's FTP listing: "Dec 12 17:36"
 * (recent files, no year) or "Jan  1  2026" (older, no time). Without a year
 * the current one is assumed, or the previous one if that would be in the
 * future.
 */
export function listingDateKey(text: string, now = new Date()): number {
  const m = /^(\w{3})\s+(\d{1,2})\s+(\d{1,2}):(\d{2})$/.exec(text.trim());
  const o = /^(\w{3})\s+(\d{1,2})\s+(\d{4})$/.exec(text.trim());
  const month = MONTHS.indexOf((m?.[1] ?? o?.[1] ?? "").toLowerCase());
  if (month < 0) return 0;
  const day = Number(m?.[2] ?? o?.[2]);
  if (o) return Date.UTC(Number(o[3]), month, day);
  let year = now.getFullYear();
  const t = Date.UTC(year, month, day, Number(m![3]), Number(m![4]));
  if (t > now.getTime() + 24 * 3600 * 1000) year -= 1;
  return Date.UTC(year, month, day, Number(m![3]), Number(m![4]));
}
