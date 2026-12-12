// SPDX-License-Identifier: AGPL-3.0-or-later
// GPS track recording state. Lives at app level so it keeps running while the
// user switches tabs.

import { useCallback, useEffect, useRef, useState } from "react";
import { errorText } from "./api";
import { distanceM, getTrackApi, watchGps, type GpsPoint, type TrackFile } from "./gps";

const FLUSH_MS = 5000;
const MAX_ACCURACY_M = 50;

export interface TrackState {
  recording: boolean;
  points: number;
  distanceM: number;
  startedAt: number | null;
  last: GpsPoint | null;
  error: string | null;
  saved: TrackFile | null;
  folder: string;
}

export function useTrack() {
  const api = getTrackApi();
  const [state, setState] = useState<TrackState>({
    recording: false,
    points: 0,
    distanceM: 0,
    startedAt: null,
    last: null,
    error: null,
    saved: null,
    folder: "",
  });
  const buffer = useRef<GpsPoint[]>([]);
  const stopWatch = useRef<(() => void) | null>(null);
  const lastKept = useRef<GpsPoint | null>(null);
  const wakeLock = useRef<{ release: () => Promise<void> } | null>(null);

  useEffect(() => {
    api.status().then((s) => setState((st) => ({ ...st, folder: s.folder })), () => {});
  }, [api]);

  const flush = useCallback(async () => {
    if (buffer.current.length === 0) return;
    const batch = buffer.current;
    buffer.current = [];
    try {
      const total = await api.add(batch);
      setState((s) => ({ ...s, points: total }));
    } catch (e) {
      buffer.current = batch.concat(buffer.current);
      setState((s) => ({ ...s, error: errorText(e) }));
    }
  }, [api]);

  useEffect(() => {
    if (!state.recording) return;
    const id = setInterval(flush, FLUSH_MS);
    return () => clearInterval(id);
  }, [state.recording, flush]);

  const start = useCallback(async () => {
    if (stopWatch.current) return;
    setState((s) => ({ ...s, error: null, saved: null }));
    try {
      const st = await api.start();
      lastKept.current = null;
      stopWatch.current = await watchGps(
        (p) => {
          const good = p.accuracy === null || p.accuracy <= MAX_ACCURACY_M;
          if (good) buffer.current.push(p);
          setState((s) => {
            const add = good && lastKept.current ? distanceM(lastKept.current, p) : 0;
            if (good) lastKept.current = p;
            return { ...s, last: p, distanceM: s.distanceM + add, error: null };
          });
        },
        (msg) => setState((s) => ({ ...s, error: msg })),
      );
      setState((s) => ({
        ...s,
        recording: true,
        points: st.points,
        distanceM: 0,
        startedAt: Date.now(),
        folder: st.folder,
      }));
      // Keep the screen on where the webview allows it: Android pauses the
      // GPS of apps in the background.
      try {
        const nav = navigator as unknown as { wakeLock?: { request: (t: string) => Promise<{ release: () => Promise<void> }> } };
        wakeLock.current = (await nav.wakeLock?.request("screen")) ?? null;
      } catch {
        wakeLock.current = null;
      }
    } catch (e) {
      stopWatch.current?.();
      stopWatch.current = null;
      await api.stop().catch(() => null);
      setState((s) => ({ ...s, recording: false, error: errorText(e) }));
    }
  }, [api]);

  const stop = useCallback(async () => {
    stopWatch.current?.();
    stopWatch.current = null;
    await flush();
    wakeLock.current?.release().catch(() => {});
    wakeLock.current = null;
    try {
      const saved = await api.stop();
      setState((s) => ({ ...s, recording: false, startedAt: null, saved }));
      return saved;
    } catch (e) {
      setState((s) => ({ ...s, recording: false, startedAt: null, error: errorText(e) }));
      return null;
    }
  }, [api, flush]);

  const list = useCallback(() => api.list(), [api]);

  return { state, start, stop, list };
}
