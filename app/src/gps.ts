// SPDX-License-Identifier: AGPL-3.0-or-later
// GPS source (phone plugin on Android/iOS, webview geolocation elsewhere)
// and the track storage API (Rust backend, or in memory for the demo).

import { isTauri } from "./api";

export interface GpsPoint {
  timeMs: number;
  lat: number;
  lon: number;
  ele: number | null;
  accuracy: number | null;
}

export interface TrackFile {
  name: string;
  path: string;
  points: number;
  start: string | null;
  end: string | null;
  distanceM: number;
}

export interface TrackStatus {
  recording: boolean;
  points: number;
  folder: string;
}

export const isMobile = typeof navigator !== "undefined" && /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);

/** Starts watching the position; returns a function that stops it. */
export async function watchGps(onPoint: (p: GpsPoint) => void, onError: (msg: string) => void): Promise<() => void> {
  if (isTauri && isMobile) {
    const geo = await import("@tauri-apps/plugin-geolocation");
    let perm = await geo.checkPermissions();
    if (perm.location !== "granted") perm = await geo.requestPermissions(["location"]);
    if (perm.location !== "granted") throw new Error("location permission denied");
    const id = await geo.watchPosition({ enableHighAccuracy: true, timeout: 15000, maximumAge: 0 }, (pos, err) => {
      if (err || !pos) return onError(err ?? "no position");
      onPoint({
        timeMs: pos.timestamp,
        lat: pos.coords.latitude,
        lon: pos.coords.longitude,
        ele: pos.coords.altitude,
        accuracy: pos.coords.accuracy,
      });
    });
    return () => {
      geo.clearWatch(id).catch(() => {});
    };
  }
  if (!("geolocation" in navigator)) throw new Error("GPS not available on this device");
  const id = navigator.geolocation.watchPosition(
    (pos) =>
      onPoint({
        timeMs: pos.timestamp,
        lat: pos.coords.latitude,
        lon: pos.coords.longitude,
        ele: pos.coords.altitude,
        accuracy: pos.coords.accuracy,
      }),
    (err) => onError(err.message),
    { enableHighAccuracy: true, timeout: 15000, maximumAge: 0 },
  );
  return () => navigator.geolocation.clearWatch(id);
}

export interface TrackApi {
  status(): Promise<TrackStatus>;
  start(): Promise<TrackStatus>;
  add(points: GpsPoint[]): Promise<number>;
  stop(): Promise<TrackFile | null>;
  list(): Promise<TrackFile[]>;
}

function tauriTracks(): TrackApi {
  const core = import("@tauri-apps/api/core");
  const call = async <T>(cmd: string, args?: Record<string, unknown>): Promise<T> => (await core).invoke<T>(cmd, args);
  return {
    status: () => call("track_status"),
    start: () => call("track_start"),
    add: (points) => call("track_add", { points }),
    stop: () => call("track_stop"),
    list: () => call("track_list"),
  };
}

/** In-memory tracks for the browser demo. */
function memoryTracks(): TrackApi {
  let current: GpsPoint[] | null = null;
  const files: TrackFile[] = [];
  const folder = "(demo)";
  return {
    async status() {
      return { recording: current !== null, points: current?.length ?? 0, folder };
    },
    async start() {
      current ??= [];
      return { recording: true, points: current.length, folder };
    },
    async add(points) {
      if (!current) throw new Error("not recording");
      current.push(...points.filter((p) => (p.accuracy ?? 0) <= 50));
      return current.length;
    },
    async stop() {
      const pts = current;
      current = null;
      if (!pts || pts.length === 0) return null;
      const d = new Date(pts[0].timeMs);
      const p = (n: number) => String(n).padStart(2, "0");
      const name = `GA300Lab-${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}.gpx`;
      const f: TrackFile = {
        name,
        path: `${folder}/${name}`,
        points: pts.length,
        start: new Date(pts[0].timeMs).toISOString(),
        end: new Date(pts[pts.length - 1].timeMs).toISOString(),
        distanceM: pathLength(pts),
      };
      files.unshift(f);
      return f;
    },
    async list() {
      return [...files];
    },
  };
}

let tracksApi: TrackApi | null = null;
export function getTrackApi(): TrackApi {
  tracksApi ??= isTauri ? tauriTracks() : memoryTracks();
  return tracksApi;
}

/** Distance in metres between two points (haversine). */
export function distanceM(a: { lat: number; lon: number }, b: { lat: number; lon: number }): number {
  const R = 6_371_008.8;
  const toRad = (x: number) => (x * Math.PI) / 180;
  const dLa = toRad(b.lat - a.lat);
  const dLo = toRad(b.lon - a.lon);
  const h = Math.sin(dLa / 2) ** 2 + Math.cos(toRad(a.lat)) * Math.cos(toRad(b.lat)) * Math.sin(dLo / 2) ** 2;
  return 2 * R * Math.asin(Math.sqrt(h));
}

export function pathLength(points: { lat: number; lon: number }[]): number {
  let d = 0;
  for (let i = 1; i < points.length; i++) d += distanceM(points[i - 1], points[i]);
  return d;
}

export function formatDistance(m: number): string {
  return m >= 1000 ? `${(m / 1000).toFixed(2)} km` : `${Math.round(m)} m`;
}
